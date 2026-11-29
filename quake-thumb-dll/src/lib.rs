//! Explorer thumbnail provider for Quake `.wal`, `.pcx` and `.lmp` files.
//!
//! Register with `regsvr32 quake_thumb.dll` (per user, no admin needed) and
//! remove with `regsvr32 /u quake_thumb.dll`.

#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;

use quake_formats::{decode_any, scale_to_fit, Palette, Rgba};
use windows::core::{implement, Error, IUnknown, Interface, Result, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_POINTER,
    HANDLE, HINSTANCE, HMODULE, MAX_PATH, S_FALSE, S_OK, TRUE,
};
use windows::Win32::Graphics::Gdi::{
    CreateDIBSection, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl, IStream};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithStream, IInitializeWithStream_Impl};
use windows::Win32::UI::Shell::{
    IThumbnailProvider, IThumbnailProvider_Impl, SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    WTSAT_ARGB, WTS_ALPHATYPE,
};

/// {9894AD0A-B9D8-4ACC-A9DB-B284F2AACDCB}
const CLSID_QUAKE_THUMB: GUID = GUID::from_u128(0x9894ad0a_b9d8_4acc_a9db_b284f2aacdcb);
/// IID_IThumbnailProvider, the key name Explorer looks up under ShellEx.
const SHELLEX_THUMBNAIL: &str = "{E357FCCD-A995-4576-B01F-234630154E96}";
const CLSID_STRING: &str = "{9894AD0A-B9D8-4ACC-A9DB-B284F2AACDCB}";
const EXTENSIONS: [&str; 3] = [".wal", ".pcx", ".lmp"];
const FRIENDLY_NAME: &str = "Quake Thumbnail Provider";

/// Largest file we will read into memory. Real Quake images are far smaller.
const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;
/// Largest thumbnail edge we will produce.
const MAX_THUMB_EDGE: u32 = 1024;

static MODULE: AtomicIsize = AtomicIsize::new(0);
static OBJECTS: AtomicU32 = AtomicU32::new(0);
static LOCKS: AtomicU32 = AtomicU32::new(0);

/// Optional override: a `q2_palette.bin` (768 bytes) next to this DLL replaces
/// the built-in Quake 2 palette, for mods that use their own. Created with
/// `quake-palette.exe`. Read on every call so changes apply at once.
fn load_palette_override() -> Option<Palette> {
    let dll = module_path().ok()?;
    let file = std::path::Path::new(&dll).parent()?.join("q2_palette.bin");
    let bytes = std::fs::read(file).ok()?;
    Palette::from_bytes(&bytes)
}

// ---------------------------------------------------------------- provider

#[implement(IInitializeWithStream, IThumbnailProvider)]
struct QuakeThumbnail {
    data: Mutex<Vec<u8>>,
}

impl QuakeThumbnail {
    fn new() -> Self {
        OBJECTS.fetch_add(1, Ordering::SeqCst);
        QuakeThumbnail { data: Mutex::new(Vec::new()) }
    }
}

impl Drop for QuakeThumbnail {
    fn drop(&mut self) {
        OBJECTS.fetch_sub(1, Ordering::SeqCst);
    }
}

impl IInitializeWithStream_Impl for QuakeThumbnail_Impl {
    fn Initialize(&self, pstream: Option<&IStream>, _grfmode: u32) -> Result<()> {
        let stream = pstream.ok_or_else(|| Error::from(E_INVALIDARG))?;
        let mut data = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0u32;
            unsafe {
                stream
                    .Read(
                        chunk.as_mut_ptr().cast(),
                        chunk.len() as u32,
                        Some(&mut read as *mut u32),
                    )
                    .ok()?;
            }
            if read == 0 {
                break;
            }
            data.extend_from_slice(&chunk[..read as usize]);
            if data.len() > MAX_FILE_BYTES {
                return Err(Error::from(E_FAIL));
            }
        }
        *self.data.lock().map_err(|_| Error::from(E_FAIL))? = data;
        Ok(())
    }
}

impl IThumbnailProvider_Impl for QuakeThumbnail_Impl {
    fn GetThumbnail(
        &self,
        cx: u32,
        phbmp: *mut HBITMAP,
        pdwalpha: *mut WTS_ALPHATYPE,
    ) -> Result<()> {
        if phbmp.is_null() || pdwalpha.is_null() {
            return Err(Error::from(E_POINTER));
        }
        let data = self.data.lock().map_err(|_| Error::from(E_FAIL))?;
        // A malformed file must never take the host process down.
        let decoded = catch_unwind(AssertUnwindSafe(|| {
            let q2 = load_palette_override().unwrap_or_else(Palette::q2);
            decode_any(&data, &q2).map(|img| scale_to_fit(&img, cx.clamp(1, MAX_THUMB_EDGE)))
        }));
        let thumb = match decoded {
            Ok(Ok(img)) => img,
            _ => return Err(Error::from(E_FAIL)),
        };
        let hbmp = create_dib(&thumb)?;
        unsafe {
            *phbmp = hbmp;
            *pdwalpha = WTSAT_ARGB;
        }
        Ok(())
    }
}

/// Build a top-down 32-bit DIB holding premultiplied BGRA, as Explorer expects
/// for `WTSAT_ARGB`.
fn create_dib(img: &Rgba) -> Result<HBITMAP> {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: img.width as i32,
            biHeight: -(img.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = ptr::null_mut();
    let hbmp = unsafe {
        CreateDIBSection(
            HDC(ptr::null_mut()),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            HANDLE(ptr::null_mut()),
            0,
        )?
    };
    if bits.is_null() {
        return Err(Error::from(E_FAIL));
    }
    let dst = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), img.data.len()) };
    for (d, s) in dst.chunks_exact_mut(4).zip(img.data.chunks_exact(4)) {
        let a = s[3] as u32;
        let premul = |c: u8| ((c as u32 * a + 127) / 255) as u8;
        d[0] = premul(s[2]); // B
        d[1] = premul(s[1]); // G
        d[2] = premul(s[0]); // R
        d[3] = s[3];
    }
    Ok(hbmp)
}

// ----------------------------------------------------------- class factory

#[implement(IClassFactory)]
struct Factory {
    _unused: u8,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> Result<()> {
        if ppvobject.is_null() || riid.is_null() {
            return Err(Error::from(E_POINTER));
        }
        unsafe { *ppvobject = ptr::null_mut() };
        if punkouter.is_some() {
            return Err(Error::from(CLASS_E_NOAGGREGATION));
        }
        let obj: IUnknown = QuakeThumbnail::new().into();
        unsafe { obj.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, flock: BOOL) -> Result<()> {
        if flock.as_bool() {
            LOCKS.fetch_add(1, Ordering::SeqCst);
        } else {
            LOCKS.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

// ---------------------------------------------------------- DLL entry points

#[no_mangle]
pub extern "system" fn DllMain(hinst: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        MODULE.store(hinst.0 as isize, Ordering::SeqCst);
    }
    TRUE
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    *ppv = ptr::null_mut();
    if *rclsid != CLSID_QUAKE_THUMB {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory { _unused: 0 }.into();
    factory.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECTS.load(Ordering::SeqCst) == 0 && LOCKS.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub extern "system" fn DllRegisterServer() -> HRESULT {
    match register() {
        Ok(()) => {
            notify_shell();
            S_OK
        }
        Err(e) => e.code(),
    }
}

#[no_mangle]
pub extern "system" fn DllUnregisterServer() -> HRESULT {
    unregister();
    notify_shell();
    S_OK
}

// -------------------------------------------------------------- registration

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn module_path() -> Result<String> {
    use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
    let hmod = HMODULE(MODULE.load(Ordering::SeqCst) as *mut c_void);
    let mut buf = [0u16; MAX_PATH as usize * 2];
    let len = unsafe { GetModuleFileNameW(hmod, &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return Err(Error::from(E_FAIL));
    }
    Ok(String::from_utf16_lossy(&buf[..len]))
}

/// Create `HKCU\Software\Classes\<subkey>` and set a string value on it
/// (`name` of `None` sets the key's default value).
fn set_string(subkey: &str, name: Option<&str>, value: &str) -> Result<()> {
    let path = wide(&format!("Software\\Classes\\{subkey}"));
    let mut key = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(path.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let name_w = name.map(wide);
        let name_p = name_w.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
        let data = wide(value);
        let bytes = std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), data.len() * 2);
        let r = RegSetValueExW(key, name_p, 0, REG_SZ, Some(bytes));
        let _ = RegCloseKey(key);
        r.ok()
    }
}

fn register() -> Result<()> {
    let dll = module_path()?;
    let clsid_key = format!("CLSID\\{CLSID_STRING}");
    set_string(&clsid_key, None, FRIENDLY_NAME)?;
    let inproc = format!("{clsid_key}\\InprocServer32");
    set_string(&inproc, None, &dll)?;
    set_string(&inproc, Some("ThreadingModel"), "Both")?;
    for ext in EXTENSIONS {
        set_string(&format!("{ext}\\ShellEx\\{SHELLEX_THUMBNAIL}"), None, CLSID_STRING)?;
    }
    Ok(())
}

fn delete_tree(subkey: &str) {
    let path = wide(&format!("Software\\Classes\\{subkey}"));
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()));
    }
}

fn unregister() {
    for ext in EXTENSIONS {
        delete_tree(&format!("{ext}\\ShellEx\\{SHELLEX_THUMBNAIL}"));
    }
    delete_tree(&format!("CLSID\\{CLSID_STRING}"));
}

fn notify_shell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
