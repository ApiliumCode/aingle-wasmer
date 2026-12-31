//! WASM engine configuration and management

use crate::module::ModuleCache;
use crate::{HostError, DEFAULT_METERING_LIMIT};
use std::sync::Arc;

#[cfg(feature = "wasmer_sys_dev")]
use wasmer::sys::Cranelift;

#[cfg(feature = "wasmer_sys_prod")]
use wasmer::sys::LLVM;

#[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
use wasmer::{Engine, Module};

#[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
mod metering {
    use parking_lot::RwLock;
    use wasmer::sys::{FunctionMiddleware, MiddlewareError, ModuleMiddleware};
    use wasmer::{wasmparser::Operator, LocalFunctionIndex};
    use wasmer_middlewares::Metering;
    use wasmer_types::ModuleInfo;

    // Wasmer 6 holds the engine lock across module compilation (Artifact::new).
    // Functions within that module can compile in parallel. Each module needs
    // fresh metering globals, while all stores must share the signature registry.
    #[derive(Debug)]
    pub(super) struct PerModule {
        pub(super) limit: u64,
        pub(super) current: RwLock<Option<Box<dyn ModuleMiddleware>>>,
    }

    impl ModuleMiddleware for PerModule {
        fn transform_module_info(&self, info: &mut ModuleInfo) -> Result<(), MiddlewareError> {
            let meter = Metering::new(self.limit, |_: &Operator<'_>| 1);
            meter.transform_module_info(info)?;
            *self.current.write() = Some(Box::new(meter));
            Ok(())
        }

        fn generate_function_middleware(
            &self,
            index: LocalFunctionIndex,
        ) -> Box<dyn FunctionMiddleware> {
            self.current
                .read()
                .as_ref()
                .expect("Wasmer transforms module metadata before compiling functions")
                .generate_function_middleware(index)
        }
    }
}

/// Configuration for the WASM engine
#[derive(Clone, Debug)]
pub struct EngineConfig {
    /// Maximum operations before timeout
    pub metering_limit: u64,
    /// Enable NaN canonicalization for determinism
    pub canonicalize_nans: bool,
    /// Optional trusted, private directory for native executable cache files.
    pub cache_path: Option<std::path::PathBuf>,
    /// Static memory bound (for iOS compatibility)
    pub static_memory_bound: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            metering_limit: DEFAULT_METERING_LIMIT,
            canonicalize_nans: true,
            cache_path: None,
            static_memory_bound: 0x4000,
        }
    }
}

/// WASM execution engine
pub struct WasmEngine {
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    inner: Engine,
    config: EngineConfig,
    cache: Arc<ModuleCache>,
}

impl WasmEngine {
    /// Create a new WASM engine with the given configuration
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    pub fn new(config: EngineConfig) -> Result<Self, HostError> {
        use wasmer::sys::{BaseTunables, CompilerConfig, NativeEngineExt};

        let metering = Arc::new(metering::PerModule {
            limit: config.metering_limit,
            current: Default::default(),
        });

        #[cfg(feature = "wasmer_sys_dev")]
        let mut compiler = Cranelift::default();

        #[cfg(feature = "wasmer_sys_prod")]
        let mut compiler = LLVM::default();

        if config.canonicalize_nans {
            compiler.canonicalize_nans(true);
        }
        compiler.push_middleware(metering);

        let mut engine = Engine::from(compiler);

        // iOS compatibility tunables
        engine.set_tunables(BaseTunables {
            static_memory_bound: config.static_memory_bound.into(),
            static_memory_offset_guard_size: 0x1_0000,
            dynamic_memory_offset_guard_size: 0x1_0000,
        });

        // Old cache entries were compiled without metering. Never reuse them
        // or a native artifact compiled with a different execution budget.
        let path = config.cache_path.as_ref().map(|root| {
            root.join(format!(
                "metered-6.1.0-{}-{}-{}-{}-{}-{}",
                std::env::consts::OS,
                std::env::consts::ARCH,
                if cfg!(feature = "wasmer_sys_prod") {
                    "llvm"
                } else {
                    "cranelift"
                },
                config.metering_limit,
                config.canonicalize_nans,
                config.static_memory_bound,
            ))
        });
        Ok(Self {
            cache: Arc::new(ModuleCache::with_engine(path, engine.clone())),
            inner: engine,
            config,
        })
    }

    /// Compile WASM bytes into a module
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    pub fn compile(&self, wasm: &[u8]) -> Result<Module, HostError> {
        Module::new(&self.inner, wasm).map_err(|e| HostError::Compilation(e.to_string()))
    }

    /// Compile with caching using a 32-byte key
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    pub fn compile_cached(&self, key: [u8; 32], wasm: &[u8]) -> Result<Arc<Module>, HostError> {
        self.cache.get(key, wasm)
    }

    /// Get a reference to the inner Wasmer engine
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    pub fn inner(&self) -> &Engine {
        &self.inner
    }

    /// Get the configuration
    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    /// Clear the module cache
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    pub fn clear_cache(&self) {
        self.cache.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    fn test_engine_creation() {
        let config = EngineConfig::default();
        let engine = WasmEngine::new(config).unwrap();
        assert!(engine.config().canonicalize_nans);
    }

    #[test]
    #[cfg(any(feature = "wasmer_sys_dev", feature = "wasmer_sys_prod"))]
    fn direct_and_cached_modules_have_independent_budgets() {
        use wasmer::{imports, Instance, Store};
        use wasmer_middlewares::metering::{get_remaining_points, MeteringPoints};

        // (module (func (export "run") (result i32) i32.const 5))
        let wasm = b"\0asm\x01\0\0\0\x01\x05\x01\x60\0\x01\x7f\x03\x02\x01\0\x07\x07\x01\x03run\0\0\x0a\x06\x01\x04\0\x41\x05\x0b";
        let directory = tempfile::tempdir().unwrap();
        for limit in [100, 0] {
            let engine = WasmEngine::new(EngineConfig {
                metering_limit: limit,
                cache_path: Some(directory.path().to_owned()),
                ..Default::default()
            })
            .unwrap();
            let check = |module: &Module| {
                let mut store = Store::new(engine.inner().clone());
                let instance = Instance::new(&mut store, module, &imports! {}).unwrap();
                let run = instance
                    .exports
                    .get_typed_function::<(), i32>(&store, "run")
                    .unwrap();
                let result = run.call(&mut store);
                let remaining = get_remaining_points(&mut store, &instance);
                if limit == 0 {
                    assert!(result.is_err());
                    assert_eq!(remaining, MeteringPoints::Exhausted);
                } else {
                    assert_eq!(result.unwrap(), 5);
                    assert!(matches!(remaining, MeteringPoints::Remaining(n) if n < limit));
                }
            };
            check(&engine.compile(wasm).unwrap());
            let cached = engine.compile_cached([7; 32], wasm).unwrap();
            check(&cached);
            assert!(Arc::ptr_eq(
                &cached,
                &engine.compile_cached([7; 32], wasm).unwrap()
            ));
            engine.clear_cache();
            check(&engine.compile_cached([7; 32], wasm).unwrap());
            check(&engine.compile(wasm).unwrap());
        }
    }
}
