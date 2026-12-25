//! Hardware temperature telemetry.
//!
//! GPU temperatures come from AMD's Display Library (`atiadlxx.dll`), which
//! exposes PMLog sensors (edge and hotspot) to normal users on systems with a
//! Radeon driver installed. The CPU reading, when present, is the PMLog CPU
//! sensor of an AMD APU. Missing libraries, unsupported sensors and
//! implausible values all yield `None`; the agent never fabricates readings.

use std::ffi::c_void;
use std::mem::{size_of, transmute_copy};
use std::sync::OnceLock;

use windows::core::{s, w, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

const ADL_OK: i32 = 0;
const ADL_PMLOG_MAX_SENSORS: usize = 256;
const ADL_PMLOG_TEMPERATURE_EDGE: usize = 8;
const ADL_PMLOG_TEMPERATURE_HOTSPOT: usize = 27;
const ADL_PMLOG_TEMPERATURE_CPU: usize = 32;
const ADL_MAX_ADAPTERS: i32 = 64;
const MAX_PLAUSIBLE_TEMP_C: i32 = 145;

type AdlMainMallocCallback = unsafe extern "system" fn(i32) -> *mut c_void;
type MainControlCreateFn =
    unsafe extern "system" fn(AdlMainMallocCallback, i32, *mut *mut c_void) -> i32;
type MainControlDestroyFn = unsafe extern "system" fn(*mut c_void) -> i32;
type NumberOfAdaptersFn = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
type QueryPMLogDataFn = unsafe extern "system" fn(*mut c_void, i32, *mut AdlPmlogDataOutput) -> i32;
type MallocFn = unsafe extern "system" fn(usize) -> *mut c_void;

/// `ADLSingleSensorData` from AMD's `adl_structures.h`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdlSingleSensorData {
    supported: i32,
    value: i32,
}

/// `ADLPMLogDataOutput`: `int size` followed by 256 sensor slots.
#[repr(C)]
struct AdlPmlogDataOutput {
    size: i32,
    sensors: [AdlSingleSensorData; ADL_PMLOG_MAX_SENSORS],
}

impl Default for AdlPmlogDataOutput {
    fn default() -> Self {
        Self {
            size: size_of::<Self>() as i32,
            sensors: [AdlSingleSensorData::default(); ADL_PMLOG_MAX_SENSORS],
        }
    }
}

struct AdlApi {
    create: MainControlCreateFn,
    destroy: MainControlDestroyFn,
    num_adapters: NumberOfAdaptersFn,
    query: QueryPMLogDataFn,
    malloc: MallocFn,
}

/// Temperatures in degrees Celsius. Every field is optional.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Temps {
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub gpu_hotspot: Option<f64>,
}

fn api() -> Option<&'static AdlApi> {
    static API: OnceLock<Option<AdlApi>> = OnceLock::new();
    API.get_or_init(load_api).as_ref()
}

unsafe fn symbol<T: Copy>(module: HMODULE, name: PCSTR) -> Option<T> {
    let proc = GetProcAddress(module, name)?;
    // Every T used here is a function pointer; `transmute_copy` sidesteps
    // generic transmute size rules, so keep the layout check explicit.
    debug_assert_eq!(size_of::<T>(), size_of_val(&proc));
    Some(transmute_copy::<_, T>(&proc))
}

fn load_api() -> Option<AdlApi> {
    unsafe {
        let adl = LoadLibraryW(w!("atiadlxx.dll")).ok()?;
        // ADL frees the memory it requests through this callback with its own
        // CRT, so hand out blocks from the system UCRT `malloc`.
        let crt = LoadLibraryW(w!("ucrtbase.dll")).ok()?;
        let malloc: MallocFn = symbol(crt, s!("malloc"))?;
        let create: MainControlCreateFn = symbol(adl, s!("ADL2_Main_Control_Create"))?;
        let destroy: MainControlDestroyFn = symbol(adl, s!("ADL2_Main_Control_Destroy"))?;
        let num_adapters: NumberOfAdaptersFn =
            symbol(adl, s!("ADL2_Adapter_NumberOfAdapters_Get"))?;
        let query: QueryPMLogDataFn = symbol(adl, s!("ADL2_New_QueryPMLogData_Get"))?;
        Some(AdlApi {
            create,
            destroy,
            num_adapters,
            query,
            malloc,
        })
    }
}

unsafe extern "system" fn adl_malloc(size: i32) -> *mut c_void {
    if size <= 0 {
        return std::ptr::null_mut();
    }
    match api() {
        Some(api) => (api.malloc)(size as usize),
        None => std::ptr::null_mut(),
    }
}

fn plausible_sensor(sensor: AdlSingleSensorData) -> Option<f64> {
    if sensor.supported != 0 && sensor.value > 0 && sensor.value <= MAX_PLAUSIBLE_TEMP_C {
        Some(sensor.value as f64)
    } else {
        None
    }
}

/// Reads AMD PMLog temperatures. Any failure degrades to an empty result.
pub fn read_temps() -> Temps {
    let Some(api) = api() else {
        return Temps::default();
    };
    unsafe {
        let mut ctx: *mut c_void = std::ptr::null_mut();
        if (api.create)(adl_malloc, 1, &mut ctx) != ADL_OK || ctx.is_null() {
            return Temps::default();
        }
        let mut temps = Temps::default();
        let mut count = 0i32;
        if (api.num_adapters)(ctx, &mut count) == ADL_OK && count > 0 {
            for index in 0..count.min(ADL_MAX_ADAPTERS) {
                let mut output = AdlPmlogDataOutput::default();
                debug_assert_eq!(output.size as usize, size_of::<AdlPmlogDataOutput>());
                if (api.query)(ctx, index, &mut output) != ADL_OK {
                    continue;
                }
                let sensor = |slot: usize| -> Option<f64> {
                    output.sensors.get(slot).copied().and_then(plausible_sensor)
                };
                if temps.gpu.is_none() {
                    if let Some(edge) = sensor(ADL_PMLOG_TEMPERATURE_EDGE) {
                        temps.gpu = Some(edge);
                        temps.gpu_hotspot = sensor(ADL_PMLOG_TEMPERATURE_HOTSPOT);
                    }
                }
                if temps.cpu.is_none() {
                    temps.cpu = sensor(ADL_PMLOG_TEMPERATURE_CPU);
                }
                if temps.gpu.is_some() && temps.cpu.is_some() {
                    break;
                }
            }
        }
        (api.destroy)(ctx);
        temps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pmlog_layout_matches_adl_abi() {
        assert_eq!(size_of::<AdlSingleSensorData>(), 8);
        assert_eq!(
            size_of::<AdlPmlogDataOutput>(),
            4 + ADL_PMLOG_MAX_SENSORS * 8
        );
        let output = AdlPmlogDataOutput::default();
        assert_eq!(output.size as usize, size_of::<AdlPmlogDataOutput>());
        assert_eq!(output.sensors.len(), ADL_PMLOG_MAX_SENSORS);
    }

    #[test]
    fn implausible_sensor_values_are_rejected() {
        let supported = |value| AdlSingleSensorData { supported: 1, value };
        assert_eq!(plausible_sensor(supported(35)), Some(35.0));
        assert_eq!(plausible_sensor(supported(0)), None);
        assert_eq!(plausible_sensor(supported(-1)), None);
        assert_eq!(plausible_sensor(supported(200)), None);
        assert_eq!(
            plausible_sensor(AdlSingleSensorData {
                supported: 0,
                value: 40
            }),
            None
        );
    }

    #[test]
    fn temperatures_are_plausible_when_reported() {
        let temps = read_temps();
        for (name, value) in [
            ("cpu", temps.cpu),
            ("gpu", temps.gpu),
            ("gpu_hotspot", temps.gpu_hotspot),
        ] {
            if let Some(celsius) = value {
                assert!(
                    celsius > 0.0 && celsius <= MAX_PLAUSIBLE_TEMP_C as f64,
                    "{name} out of range: {celsius}"
                );
            }
        }
    }
}
