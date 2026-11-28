//! O protocolo do greetd (o daemon de login): mensagens JSON, cada uma precedida do
//! tamanho (4 bytes, na ordem da máquina), por um socket Unix (`$GREETD_SOCK`).
//!
//! O caminho de um login:
//! 1. `create_session` com o nome da conta;
//! 2. o greetd pede a senha (`auth_message`) — respondemos com `post_auth_message_response`;
//! 3. `success` → `start_session` com o comando da sessão → o greetd abre a sessão
//!    assim que a tela de login fechar.
//!
//! Em erro (senha errada), `cancel_session` e o usuário tenta de novo.

use std::io::{Read, Write};

use serde_json::{Value, json};

/// Escreve uma mensagem (tamanho + JSON).
pub fn send(stream: &mut impl Write, message: &Value) -> std::io::Result<()> {
    let body = message.to_string();
    stream.write_all(&(body.len() as u32).to_ne_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}

/// Lê uma mensagem.
pub fn receive(stream: &mut impl Read) -> std::io::Result<Value> {
    let mut len = [0u8; 4];
    stream.read_exact(&mut len)?;
    let mut body = vec![0u8; u32::from_ne_bytes(len) as usize];
    stream.read_exact(&mut body)?;
    serde_json::from_slice(&body).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Faz o login e pede para abrir a sessão `command`. `Err` = a mensagem para mostrar.
pub fn login(
    stream: &mut (impl Read + Write),
    user: &str,
    password: &str,
    command: &[String],
) -> Result<(), String> {
    let io = |e: std::io::Error| format!("Login service: {e}");
    send(stream, &json!({ "type": "create_session", "username": user })).map_err(io)?;
    loop {
        let reply = receive(stream).map_err(io)?;
        match reply["type"].as_str() {
            Some("success") => break,
            Some("auth_message") => {
                // Senha (secret) ou outra pergunta: respondemos a senha; avisos (info,
                // error) só pedem confirmação, sem resposta.
                let answer = match reply["auth_message_type"].as_str() {
                    Some("secret") | Some("visible") => json!(password),
                    _ => Value::Null,
                };
                send(
                    stream,
                    &json!({ "type": "post_auth_message_response", "response": answer }),
                )
                .map_err(io)?;
            }
            _ => {
                let _ = send(stream, &json!({ "type": "cancel_session" }));
                let _ = receive(stream);
                let text = reply["description"]
                    .as_str()
                    .unwrap_or("The password is incorrect. Try again.");
                return Err(text.to_string());
            }
        }
    }
    send(
        stream,
        &json!({ "type": "start_session", "cmd": command, "env": [] }),
    )
    .map_err(io)?;
    let reply = receive(stream).map_err(io)?;
    if reply["type"] == "success" {
        Ok(())
    } else {
        Err(reply["description"]
            .as_str()
            .unwrap_or("Cannot start the session")
            .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    /// Um greetd de mentira do outro lado do socket: aceita a senha "right".
    fn fake_greetd(mut server: UnixStream) -> Vec<Value> {
        let mut seen = Vec::new();
        while let Ok(message) = receive(&mut server) {
            seen.push(message.clone());
            let reply = match message["type"].as_str() {
                Some("create_session") => {
                    json!({ "type": "auth_message", "auth_message_type": "secret", "auth_message": "Password:" })
                }
                Some("post_auth_message_response") if message["response"] == "right" => {
                    json!({ "type": "success" })
                }
                Some("post_auth_message_response") => {
                    json!({ "type": "error", "error_type": "auth_error", "description": "Wrong password" })
                }
                _ => json!({ "type": "success" }),
            };
            if send(&mut server, &reply).is_err() {
                break;
            }
        }
        seen
    }

    #[test]
    fn login_flow() {
        let (mut client, server) = UnixStream::pair().unwrap();
        let greetd = std::thread::spawn(move || fake_greetd(server));
        let cmd = vec!["clover-session".to_string()];
        assert_eq!(login(&mut client, "maria", "right", &cmd), Ok(()));
        drop(client);
        let seen = greetd.join().unwrap();
        assert_eq!(seen[0]["username"], "maria");
        assert_eq!(seen.last().unwrap()["cmd"][0], "clover-session");
    }

    #[test]
    fn wrong_password() {
        let (mut client, server) = UnixStream::pair().unwrap();
        let greetd = std::thread::spawn(move || fake_greetd(server));
        let result = login(&mut client, "maria", "wrong", &["clover-session".to_string()]);
        assert_eq!(result, Err("Wrong password".to_string()));
        drop(client);
        let seen = greetd.join().unwrap();
        assert!(seen.iter().any(|m| m["type"] == "cancel_session"));
        assert!(!seen.iter().any(|m| m["type"] == "start_session"));
    }
}
