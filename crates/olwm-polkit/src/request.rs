//! O pedido que o agente passa para a janela, pela entrada padrão dela: uma linha por
//! campo (nunca pela linha de comando, que outros programas conseguem ler).

/// O que a janela precisa mostrar e usar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// O texto do polkit ("Authentication is required to install software").
    pub message: String,
    /// A ação (`org.freedesktop.packagekit.package-install`...).
    pub action_id: String,
    /// O comando que vai rodar como root, quando o polkit conta (`pkexec`).
    pub command_line: String,
    /// O "bilhete" desta autenticação (vai para o `polkit-agent-helper-1`).
    pub cookie: String,
    /// Quem pode confirmar (nomes de usuário); o primeiro é o sugerido.
    pub users: Vec<String>,
}

/// Uma linha só (quebras viram espaço: cada campo ocupa uma linha).
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

impl Request {
    /// O texto para a entrada da janela: mensagem, ação, comando, bilhete e um usuário
    /// por linha.
    pub fn encode(&self) -> String {
        let mut lines = vec![
            one_line(&self.message),
            one_line(&self.action_id),
            one_line(&self.command_line),
            one_line(&self.cookie),
        ];
        lines.extend(self.users.iter().map(|u| one_line(u)));
        lines.join("\n") + "\n"
    }

    /// O contrário de `encode`. `None` se faltar algum campo ou usuário.
    pub fn decode(text: &str) -> Option<Request> {
        let mut lines = text.lines();
        let request = Request {
            message: lines.next()?.to_string(),
            action_id: lines.next()?.to_string(),
            command_line: lines.next()?.to_string(),
            cookie: lines.next()?.to_string(),
            users: lines.filter(|l| !l.is_empty()).map(str::to_string).collect(),
        };
        if request.cookie.is_empty() || request.users.is_empty() {
            return None;
        }
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vai_e_volta() {
        let request = Request {
            message: "Install\nsoftware".into(),
            action_id: "org.x.install".into(),
            command_line: String::new(),
            cookie: "3-abc-1".into(),
            users: vec!["ana".into(), "root".into()],
        };
        let back = Request::decode(&request.encode()).unwrap();
        assert_eq!(back.message, "Install software");
        assert_eq!(back.command_line, "");
        assert_eq!(back.users, ["ana", "root"]);
        assert_eq!(Request::decode("a\nb\nc\ncookie\n"), None);
        assert_eq!(Request::decode("a\nb"), None);
    }
}
