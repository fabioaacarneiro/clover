//! O agente do polkit do clover (decisão D22): quando um programa precisa de permissão
//! de administrador (instalar um app, montar um disco, `pkexec`...), o serviço do
//! polkit pede ao agente da sessão que confirme a senha.
//!
//! Dois programas:
//! - `clover-polkit-agent`: fica no D-Bus do sistema, registrado como o agente da sessão;
//!   a cada pedido abre a janela e espera ela terminar;
//! - `clover-polkit-dialog`: a janela (clover-ui) que pede a senha e a confere pelo
//!   `polkit-agent-helper-1`, o programa do próprio polkit (com permissão de root) que
//!   fala com o PAM. A senha vai da janela direto para ele: nem o agente a vê, e nada
//!   do clover roda como root.
//!
//! Partes puras (com testes): `helper.rs` (a conversa com o `polkit-agent-helper-1`),
//! `users.rs` (quem pode confirmar: usuários e grupos) e `request.rs` (o pedido que o
//! agente passa para a janela).

pub mod helper;
pub mod request;
pub mod users;
