//! Envía una carpeta a la papelera del sistema.
//!
//! Si la papelera no la puede guardar, devuelve un error y la deja en su sitio:
//! nunca la borra de forma definitiva por su cuenta.

use std::path::Path;

#[cfg(target_os = "linux")]
pub fn trash(path: &Path) -> Result<(), String> {
    use gio::prelude::FileExt;
    gio::File::for_path(path)
        .trash(gio::Cancellable::NONE)
        .map_err(|e| e.message().to_string())
}

#[cfg(windows)]
pub fn trash(path: &Path) -> Result<(), String> {
    let path = path.to_path_buf();
    // COM se prepara por hilo: uno propio evita chocar con el de la interfaz.
    std::thread::spawn(move || recycle(&path).map_err(|e| describe(&e)))
        .join()
        .map_err(|_| String::from("la papelera de Windows no respondió"))?
}

/// Usa `ITransferSource::RecycleItem` y no `IFileOperation::DeleteItem`, porque
/// este último borra de forma definitiva lo que no cabe en la papelera.
#[cfg(windows)]
fn recycle(path: &Path) -> windows::core::Result<()> {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{
        BHID_Transfer, FOLDERID_RecycleBinFolder, IShellItem, ITransferSource, KF_FLAG_DEFAULT,
        SHCreateItemFromParsingName, SHGetKnownFolderItem, TSF_NORMAL,
    };
    use windows::core::HSTRING;

    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: solo existe si `CoInitializeEx` tuvo éxito en este hilo.
            unsafe { CoUninitialize() }
        }
    }

    // SAFETY: COM está iniciado en este hilo mientras viven los objetos, que se
    // liberan antes que `_com`, y `HSTRING` termina en nulo.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Com;
        let bin: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let source: ITransferSource = item.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
        source.RecycleItem(&item, &bin, TSF_NORMAL.0 as u32)?;
    }
    Ok(())
}

#[cfg(windows)]
fn describe(error: &windows::core::Error) -> String {
    use windows::Win32::UI::Shell::{
        COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
        COPYENGINE_E_SHARING_VIOLATION_SRC,
    };
    let code = error.code();
    let name = match code {
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => "RECYCLE_SIZE_TOO_BIG",
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG => "RECYCLE_PATH_TOO_LONG",
        COPYENGINE_E_RECYCLE_FORCE_NUKE | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => {
            "RECYCLE_BIN_NOT_AVAILABLE"
        }
        COPYENGINE_E_SHARING_VIOLATION_SRC => "SHARING_VIOLATION",
        _ => return error.to_string(),
    };
    format!("{name} ({:#010x})", code.0)
}
