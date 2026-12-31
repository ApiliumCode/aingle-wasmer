use aingle_wasmer_host::prelude::*;
use std::sync::Arc;

// Export one page of memory and echo(ptr, len) -> (ptr << 32) | len.
// The guest returns the envelope written by WasmInstance::call_raw.
const ECHO: &[u8] = b"\0asm\x01\0\0\0\
    \x01\x07\x01\x60\x02\x7f\x7f\x01\x7e\
    \x03\x02\x01\0\x05\x03\x01\0\x01\
    \x07\x11\x02\x06memory\x02\0\x04echo\0\0\
    \x0a\x0e\x01\x0c\0\x20\0\xad\x42\x20\x86\x20\x01\xad\x84\x0b";

fn main() -> Result<(), HostError> {
    for metering_limit in [100, 0] {
        let engine = WasmEngine::new(EngineConfig {
            metering_limit,
            cache_path: Some("cache".into()),
            ..Default::default()
        })?;
        let module = engine.compile_cached([7; 32], ECHO)?;
        assert!(Arc::ptr_eq(&module, &engine.compile_cached([7; 32], ECHO)?));
        engine.clear_cache();
        let reloaded = engine.compile_cached([7; 32], ECHO)?;
        for compiled in [&engine.compile(ECHO)?, &*module, &*reloaded] {
            let mut instance = WasmInstance::new(&engine, compiled)?;
            let result = instance.call_raw("echo", b"round trip");
            if metering_limit == 0 {
                assert!(matches!(result, Err(HostError::Runtime(_))));
            } else {
                assert_eq!(result?, b"round trip");
            }
        }
    }
    Ok(())
}
