use crate::status::{badge, Badge};
use std::{
    ffi::c_void,
    fs,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{
        CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, HMODULE, S_FALSE, S_OK,
    },
    System::{
        Com::{IClassFactory, IClassFactory_Impl},
        LibraryLoader::{
            GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        },
    },
    UI::Shell::{IShellIconOverlayIdentifier, IShellIconOverlayIdentifier_Impl, ISIOI_ICONFILE},
};
use windows_core::{
    implement, Error, IUnknown, Interface, Ref, Result, BOOL, GUID, HRESULT, PCWSTR, PWSTR,
};
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

const OVERLAYS: [(Badge, u128, &str, &str); 3] = [
    (
        Badge::Synced,
        0x8f1c2a70_5b1e_4c59_9a51_1d2f6b0c4e11,
        "Synced",
        "synced.ico",
    ),
    (
        Badge::Syncing,
        0x8f1c2a70_5b1e_4c59_9a51_1d2f6b0c4e12,
        "Syncing",
        "syncing.ico",
    ),
    (
        Badge::Error,
        0x8f1c2a70_5b1e_4c59_9a51_1d2f6b0c4e13,
        "Error",
        "error.ico",
    ),
];
const IDENTIFIERS: &str =
    "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ShellIconOverlayIdentifiers";
const CACHE_LIFETIME: Duration = Duration::from_secs(1);

static CACHE: Mutex<Option<(Instant, String)>> = Mutex::new(None);

fn current_status() -> String {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match cache.as_ref() {
        Some((read, text)) if read.elapsed() < CACHE_LIFETIME => text.clone(),
        _ => {
            let text = std::env::var_os("LOCALAPPDATA")
                .and_then(|data| {
                    fs::read_to_string(PathBuf::from(data).join("DriveBridge").join("status")).ok()
                })
                .unwrap_or_default()
                .to_lowercase();
            *cache = Some((Instant::now(), text.clone()));
            text
        }
    }
}

fn library_path() -> Result<PathBuf> {
    let mut module = HMODULE::default();
    let mut buffer = [0u16; 1024];
    let length = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(library_path as *const () as *const u16),
            &mut module,
        )?;
        GetModuleFileNameW(Some(module), &mut buffer) as usize
    };
    if length == 0 || length == buffer.len() {
        return Err(Error::from_hresult(E_FAIL));
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
}

#[implement(IShellIconOverlayIdentifier)]
struct Overlay(usize);

impl IShellIconOverlayIdentifier_Impl for Overlay_Impl {
    fn IsMemberOf(&self, path: &PCWSTR, _attributes: u32) -> Result<()> {
        let path = unsafe { path.to_string() }?;
        if badge(&current_status(), &path) == Some(OVERLAYS[self.0].0) {
            Ok(())
        } else {
            Err(Error::from_hresult(S_FALSE))
        }
    }

    fn GetOverlayInfo(
        &self,
        icon: PWSTR,
        capacity: i32,
        index: *mut i32,
        flags: *mut u32,
    ) -> Result<()> {
        let file = library_path()?.with_file_name(OVERLAYS[self.0].3);
        let wide: Vec<u16> = file.to_string_lossy().encode_utf16().chain([0]).collect();
        if wide.len() > capacity as usize {
            return Err(Error::from_hresult(E_FAIL));
        }
        unsafe {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), icon.0, wide.len());
            *index = 0;
            *flags = ISIOI_ICONFILE;
        }
        Ok(())
    }

    fn GetPriority(&self) -> Result<i32> {
        Ok(0)
    }
}

#[implement(IClassFactory)]
struct Factory(usize);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        interface: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if !outer.is_null() {
            return Err(Error::from_hresult(CLASS_E_NOAGGREGATION));
        }
        let overlay: IShellIconOverlayIdentifier = Overlay(self.0).into();
        unsafe { overlay.query(interface, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[no_mangle]
unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    interface: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    let Some(kind) = OVERLAYS
        .iter()
        .position(|overlay| GUID::from_u128(overlay.1) == *class)
    else {
        return CLASS_E_CLASSNOTAVAILABLE;
    };
    let factory: IClassFactory = Factory(kind).into();
    factory.query(interface, object)
}

#[no_mangle]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

fn register() -> std::io::Result<()> {
    let library = library_path().map_err(std::io::Error::other)?;
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    for (_, id, name, _) in OVERLAYS {
        let id = format!("{{{:?}}}", GUID::from_u128(id));
        let (server, _) =
            machine.create_subkey(format!("SOFTWARE\\Classes\\CLSID\\{id}\\InprocServer32"))?;
        server.set_value("", &library.as_os_str())?;
        server.set_value("ThreadingModel", &"Apartment")?;
        let (identifier, _) =
            machine.create_subkey(format!("{IDENTIFIERS}\\  DriveBridge{name}"))?;
        identifier.set_value("", &id)?;
    }
    Ok(())
}

#[no_mangle]
extern "system" fn DllRegisterServer() -> HRESULT {
    register().map_or(E_FAIL, |()| S_OK)
}

#[no_mangle]
extern "system" fn DllUnregisterServer() -> HRESULT {
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    for (_, id, name, _) in OVERLAYS {
        let id = format!("{{{:?}}}", GUID::from_u128(id));
        let _ = machine.delete_subkey_all(format!("SOFTWARE\\Classes\\CLSID\\{id}"));
        let _ = machine.delete_subkey_all(format!("{IDENTIFIERS}\\  DriveBridge{name}"));
    }
    S_OK
}
