//! Conferir a senha de uma conta pelo PAM (o mesmo sistema do login do Linux), para
//! o bloqueio de tela.
//!
//! A biblioteca do PAM é carregada na hora (`dlopen` de `libpam.so.0`, presente em
//! todo Linux): o clover não precisa do pacote de desenvolvimento para compilar. Esta é
//! a única parte do clover que conversa com C; cada `unsafe` diz por que é seguro.
//!
//! Serviço: `/etc/pam.d/clover` (instalado pelo `tools/install.sh`), ou o `login`.

use std::ffi::{CStr, CString, c_char, c_int, c_void};

#[repr(C)]
struct PamMessage {
    msg_style: c_int,
    msg: *const c_char,
}

#[repr(C)]
struct PamResponse {
    resp: *mut c_char,
    resp_retcode: c_int,
}

#[repr(C)]
struct PamConv {
    conv: extern "C" fn(c_int, *mut *const PamMessage, *mut *mut PamResponse, *mut c_void) -> c_int,
    appdata: *mut c_void,
}

const PAM_SUCCESS: c_int = 0;
const PAM_BUF_ERR: c_int = 5;
const PAM_CONV_ERR: c_int = 19;
const PAM_PROMPT_ECHO_OFF: c_int = 1;
const PAM_PROMPT_ECHO_ON: c_int = 2;

/// O PAM pergunta; respondemos a senha nas perguntas "sem eco" e vazio nas outras.
extern "C" fn conversation(
    count: c_int,
    messages: *mut *const PamMessage,
    responses: *mut *mut PamResponse,
    appdata: *mut c_void,
) -> c_int {
    if count <= 0 || count > 32 || messages.is_null() || responses.is_null() || appdata.is_null() {
        return PAM_CONV_ERR;
    }
    // Seguro: o PAM garante `count` mensagens válidas; `appdata` é a `CString` da
    // senha que passamos em `check_password` e que vive até o fim dela. As respostas
    // vêm do `calloc`/`strdup` porque o PAM as libera com `free`.
    unsafe {
        let out = libc::calloc(count as usize, std::mem::size_of::<PamResponse>()) as *mut PamResponse;
        if out.is_null() {
            return PAM_BUF_ERR;
        }
        let password = &*(appdata as *const CString);
        for i in 0..count as usize {
            let message = &**messages.add(i);
            let response = &mut *out.add(i);
            response.resp = match message.msg_style {
                PAM_PROMPT_ECHO_OFF => libc::strdup(password.as_ptr()),
                PAM_PROMPT_ECHO_ON => libc::strdup(c"".as_ptr()),
                _ => std::ptr::null_mut(),
            };
        }
        *responses = out;
    }
    PAM_SUCCESS
}

fn service() -> &'static CStr {
    if std::path::Path::new("/etc/pam.d/clover").exists() {
        c"clover"
    } else {
        c"login"
    }
}

/// Confere a senha da conta `user`. Leva até alguns segundos (o PAM espera um pouco
/// em senha errada): chamar fora da linha da tela. No modo de teste do sistema, a
/// senha certa é `test`.
pub fn check_password(user: &str, password: &str) -> Result<(), String> {
    if crate::fake() {
        return if password == "test" {
            Ok(())
        } else {
            Err("wrong password".into())
        };
    }
    type Start =
        unsafe extern "C" fn(*const c_char, *const c_char, *const PamConv, *mut *mut c_void) -> c_int;
    type Call = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    let secret = CString::new(password).map_err(|_| "invalid password".to_string())?;
    let user = CString::new(user).map_err(|_| "invalid user".to_string())?;
    // Seguro: as funções vêm da própria libpam (assinaturas da documentação do PAM);
    // a conversa recebe um ponteiro para `secret`, que vive até o fim deste bloco.
    let code = unsafe {
        let lib = libc::dlopen(c"libpam.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
        if lib.is_null() {
            return Err("libpam not found".into());
        }
        let symbol = |name: &CStr| libc::dlsym(lib, name.as_ptr());
        let (start, auth, account, end) = (
            symbol(c"pam_start"),
            symbol(c"pam_authenticate"),
            symbol(c"pam_acct_mgmt"),
            symbol(c"pam_end"),
        );
        if start.is_null() || auth.is_null() || account.is_null() || end.is_null() {
            return Err("libpam is incomplete".into());
        }
        let start: Start = std::mem::transmute(start);
        let auth: Call = std::mem::transmute(auth);
        let account: Call = std::mem::transmute(account);
        let end: Call = std::mem::transmute(end);
        let conv = PamConv {
            conv: conversation,
            appdata: &secret as *const CString as *mut c_void,
        };
        let mut handle: *mut c_void = std::ptr::null_mut();
        let mut code = start(service().as_ptr(), user.as_ptr(), &conv, &mut handle);
        if code == PAM_SUCCESS {
            code = auth(handle, 0);
            if code == PAM_SUCCESS {
                code = account(handle, 0);
            }
            end(handle, code);
        }
        // A biblioteca fica carregada (módulos do PAM podem continuar apontando para ela).
        code
    };
    // Apaga a cópia da senha da memória.
    let mut bytes = secret.into_bytes();
    bytes.iter_mut().for_each(|b| *b = 0);
    if code == PAM_SUCCESS {
        Ok(())
    } else {
        Err(format!("PAM error {code}"))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn unknown_user_is_refused() {
        // Conta que não existe: o PAM tem de recusar (nunca aceitar).
        assert!(super::check_password("clover-user-that-does-not-exist", "x").is_err());
    }
}
