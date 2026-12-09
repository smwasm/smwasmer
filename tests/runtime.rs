use smwasmer::{AsContextMut, Engine, Linker, Module, Store};

fn section(wasm: &mut Vec<u8>, id: u8, content: &[u8]) {
    wasm.push(id);
    push_length(wasm, content.len());
    wasm.extend(content);
}

fn push_length(wasm: &mut Vec<u8>, mut length: usize) {
    while length >= 128 {
        wasm.push((length as u8 & 0x7f) | 0x80);
        length >>= 7;
    }
    wasm.push(length as u8);
}

fn module_bytes() -> Vec<u8> {
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    // A function type (i32) -> i32, imported as env.host.
    section(&mut wasm, 1, &[1, 0x60, 1, 0x7f, 1, 0x7f]);
    section(&mut wasm, 2, b"\x01\x03env\x04host\x00\x00");
    section(&mut wasm, 3, &[1, 0]);
    section(&mut wasm, 5, &[1, 1, 1, 2]);
    section(&mut wasm, 7, b"\x02\x06memory\x02\x00\x03run\x00\x01");
    // run(addr) calls host(addr), then adds byte memory[addr].
    section(
        &mut wasm,
        10,
        &[1, 12, 0, 0x20, 0, 0x10, 0, 0x20, 0, 0x2d, 0, 0, 0x6a, 0x0b],
    );
    section(&mut wasm, 11, &[1, 0, 0x41, 7, 0x0b, 1, 5]);
    wasm
}

#[test]
fn host_calls_and_memory_use_the_same_instance() {
    let engine = Engine::default();
    check_host_calls_and_memory(
        &engine,
        &Module::from_binary(&engine, &module_bytes()).unwrap(),
    );
}

fn check_host_calls_and_memory(engine: &Engine, module: &Module) {
    let mut store = Store::new(engine, 0_i32);
    let mut linker = Linker::new(engine);
    assert!(linker.instantiate(&mut store, module).is_err());
    linker
        .func_wrap(
            "env",
            "host",
            |mut caller: smwasmer::Caller<'_, i32>, addr: i32| {
                let memory = caller.get_export("memory").unwrap().into_memory().unwrap();
                let mut bytes = [0];
                memory.read(caller.as_context_mut(), addr as usize, &mut bytes)?;
                *caller.data_mut() += 1;
                Ok(i32::from(bytes[0]) + *caller.data())
            },
        )
        .unwrap();
    let instance = linker.instantiate(&mut store, module).unwrap();
    let func = instance
        .get_typed_func::<i32, i32>(&mut store, "run")
        .unwrap();
    assert!(
        instance
            .get_typed_func::<(), i32>(&mut store, "run")
            .is_err()
    );
    let memory = instance.get_memory(&mut store, "memory").unwrap();
    assert_eq!(func.call(&mut store, 7).unwrap(), 11);
    memory.write(&mut store, 7, &[9]).unwrap();
    assert_eq!(func.call(&mut store, 7).unwrap(), 20);
    assert_eq!(memory.size(&mut store), 1);
    assert_eq!(memory.grow(&mut store, 1).unwrap(), 1);
    assert_eq!(memory.size(&mut store), 2);
    assert!(memory.grow(&mut store, 1).is_err());
    assert!(memory.write(&mut store, 2 * 65536 - 1, &[1, 2]).is_err());
    let mut new_page = [1];
    memory.read(&mut store, 65536, &mut new_page).unwrap();
    assert_eq!(new_page, [0]);
    assert!(func.call(&mut store, -1).is_err());
}

fn branching_loop() -> Vec<u8> {
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    section(&mut wasm, 1, &[1, 0x60, 1, 0x7f, 1, 0x7f]);
    section(&mut wasm, 3, &[1, 0]);
    section(&mut wasm, 7, b"\x01\x03run\x00\x00");
    let body = [
        1, 1, 0x7f, // extra i32 local
        0x02, 0x40, 0x03, 0x40, // block, loop
        0x20, 0, 0x45, 0x0d, 1, // break when n == 0
        0x20, 1, 0x20, 0, 0x6a, 0x21, 1, // sum += n
        0x20, 0, 0x41, 1, 0x6b, 0x21, 0, // n -= 1
        0x0c, 0, 0x0b, 0x0b, 0x20, 1, 0x0b,
    ];
    let mut code = vec![1, body.len() as u8];
    code.extend(body);
    section(&mut wasm, 10, &code);
    wasm
}

fn check_branching_loop(engine: &Engine, module: &Module) {
    let mut store = Store::new(engine, ());
    let instance = Linker::new(engine).instantiate(&mut store, module).unwrap();
    let run = instance
        .get_typed_func::<i32, i32>(&mut store, "run")
        .unwrap();
    assert_eq!(run.call(&mut store, 10).unwrap(), 55);
}

#[test]
fn parses_and_executes_a_branching_loop() {
    let engine = Engine::default();
    let wasm = branching_loop();
    check_branching_loop(&engine, &Module::from_binary(&engine, &wasm).unwrap());
    assert!(Module::from_binary(&engine, &wasm[..wasm.len() - 1]).is_err());
}

fn deeply_nested_blocks() -> Vec<u8> {
    const DEPTH: usize = 96;
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    section(&mut wasm, 1, &[1, 0x60, 0, 1, 0x7f]);
    section(&mut wasm, 3, &[1, 0]);
    section(&mut wasm, 7, b"\x01\x03run\x00\x00");

    let mut body = vec![0, 0x02, 0x7f]; // Outer block returns an i32.
    for _ in 1..DEPTH {
        body.extend([0x02, 0x40]);
    }
    body.extend([0x41, 41, 0x0c, (DEPTH - 1) as u8]); // Branch to outer block.
    body.extend(std::iter::repeat_n(0x0b, DEPTH - 1));
    body.extend([0x41, 0, 0x0b, 0x41, 1, 0x6a, 0x0b]); // Add 1 after the branch.
    let mut code = vec![1];
    push_length(&mut code, body.len());
    code.extend(body);
    section(&mut wasm, 10, &code);
    wasm
}

fn check_deeply_nested_blocks(engine: &Engine, module: &Module) {
    let mut store = Store::new(engine, ());
    let instance = Linker::new(engine).instantiate(&mut store, module).unwrap();
    let run = instance
        .get_typed_func::<(), i32>(&mut store, "run")
        .unwrap();
    assert_eq!(run.call(&mut store, ()).unwrap(), 42);
}

#[test]
fn executes_deeply_nested_blocks() {
    let engine = Engine::default();
    let module = Module::from_binary(&engine, &deeply_nested_blocks()).unwrap();
    check_deeply_nested_blocks(&engine, &module);
}

#[test]
fn native_artifacts_execute_branches_imports_and_memory_operations() {
    let engine = Engine::default();
    let compile_and_load = |wasm: &[u8]| {
        let artifact = engine.precompile_module(wasm).unwrap();
        assert!(!artifact.windows(wasm.len()).any(|window| window == wasm));
        // SAFETY: This artifact was produced by the compiler immediately above.
        unsafe { Module::deserialize(&engine, &artifact).unwrap() }
    };
    check_branching_loop(&engine, &compile_and_load(&branching_loop()));
    check_deeply_nested_blocks(&engine, &compile_and_load(&deeply_nested_blocks()));
    check_host_calls_and_memory(&engine, &compile_and_load(&module_bytes()));
}

#[test]
fn in_memory_loading_and_precompilation_reject_wat() {
    let engine = Engine::default();
    let wasm = b"\0asm\x01\0\0\0";
    let wat = b"(module)";
    Module::new(&engine, wasm).unwrap();
    engine.precompile_module(wasm).unwrap();

    assert!(Module::new(&engine, wat).is_err());
    assert!(engine.precompile_module(wat).is_err());
}
