//! Árvore de containers do modo tiling, no estilo do i3.
//!
//! Este arquivo é só lógica (nada de Smithay), para ser fácil de ler e de testar.
//! O compositor guarda uma árvore por workspace e, a cada mudança, pede a
//! [`Tree::arrange`] os retângulos de cada janela e de cada barra de título.
//!
//! Como o i3 organiza as janelas:
//! - a árvore tem **containers**; cada container tem filhos (janelas ou outros
//!   containers) e um **layout**: lado a lado (`SplitH`), um embaixo do outro
//!   (`SplitV`), em abas (`Tabbed`) ou em pilha de títulos (`Stacked`);
//! - uma janela nova entra no mesmo container da janela em foco, logo depois dela;
//! - `split h`/`split v` diz como a **próxima** janela vai dividir o espaço da atual;
//! - cada filho tem um **peso**: a fração do espaço que ocupa no container.
//!
//! Simplificação em relação ao i3: um container que fica com um filho só (depois de
//! fechar janelas) é desfeito e o filho sobe um nível. Assim não sobram containers
//! "invisíveis" confundindo o foco e o movimento.

/// Identificador de uma janela na árvore (o compositor decide os números).
pub type WindowId = u64;

/// Retângulo simples em pontos lógicos (`x`, `y` = canto de cima à esquerda).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && x < (self.x + self.w) as f64
            && y >= self.y as f64
            && y < (self.y + self.h) as f64
    }

    fn center(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    /// O retângulo encolhido `n` pontos de cada lado.
    pub fn shrink(&self, n: i32) -> Rect {
        Rect::new(
            self.x + n,
            self.y + n,
            (self.w - 2 * n).max(1),
            (self.h - 2 * n).max(1),
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Filhos lado a lado (divide a largura).
    SplitH,
    /// Filhos um embaixo do outro (divide a altura).
    SplitV,
    /// Um filho visível por vez; os títulos viram abas numa linha.
    Tabbed,
    /// Um filho visível por vez; os títulos ficam empilhados.
    Stacked,
}

impl Layout {
    /// Lê o nome do `config.lua` (`tiling.default_layout`).
    pub fn from_name(name: &str) -> Layout {
        match name {
            "splitv" => Layout::SplitV,
            "tabbed" => Layout::Tabbed,
            "stacking" | "stacked" => Layout::Stacked,
            _ => Layout::SplitH,
        }
    }

    /// Os filhos ficam na horizontal (esquerda/direita)?
    fn is_horizontal(self) -> bool {
        matches!(self, Layout::SplitH | Layout::Tabbed)
    }
}

/// Direção de foco/movimento.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

impl Dir {
    fn is_horizontal(self) -> bool {
        matches!(self, Dir::Left | Dir::Right)
    }

    /// Para trás na lista de filhos (esquerda ou cima)?
    fn is_backward(self) -> bool {
        matches!(self, Dir::Left | Dir::Up)
    }
}

/// Um nó da árvore: uma janela ou um container com filhos.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Window(WindowId),
    Container(Container),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Container {
    pub layout: Layout,
    pub children: Vec<Child>,
    /// Índice do filho que tem (ou teve por último) o foco dentro deste container.
    pub focused: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub node: Node,
    /// Fração do espaço do container (os pesos dos irmãos somam ~1.0).
    pub weight: f64,
}

/// Uma barra de título a desenhar (de uma janela, ou a aba de um container).
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBox {
    pub rect: Rect,
    /// A janela dona do título; `None` = um container dentro de abas/pilha.
    pub window: Option<WindowId>,
    /// Janelas dentro do container (para o rótulo da aba); vazio para uma janela.
    pub inside: Vec<WindowId>,
    /// O foco do teclado está nesta janela (ou dentro deste container).
    pub focused: bool,
}

/// Resultado de [`Tree::arrange`]: onde fica cada janela e cada título.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arrangement {
    /// Janelas visíveis e a área do conteúdo de cada uma.
    pub windows: Vec<(WindowId, Rect)>,
    /// Janelas escondidas atrás de outra aba.
    pub hidden: Vec<WindowId>,
    pub titles: Vec<TitleBox>,
}

/// Medidas usadas para arranjar (vêm do `config.lua`).
#[derive(Clone, Copy, Debug)]
pub struct Metrics {
    /// Altura da barra de título (0 = sem barras, o `border pixel` do i3).
    pub title_height: i32,
    /// Espaço entre janelas (`tiling.gaps_inner`).
    pub gap_inner: i32,
    /// Espaço entre as janelas e a borda da tela (`tiling.gaps_outer`).
    pub gap_outer: i32,
}

/// A árvore de um workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    pub root: Container,
    /// Caminho até o nó em foco: índices dos filhos a partir da raiz. Vazio = a raiz
    /// (sem janelas, ou depois de `focus parent` até o topo).
    pub focus: Vec<usize>,
    /// O layout que o próximo `split` dá à janela em foco (i3: `split h`/`split v`).
    pub default_layout: Layout,
}

impl Tree {
    pub fn new(default_layout: Layout) -> Self {
        Self {
            root: Container {
                layout: default_layout,
                children: Vec::new(),
                focused: 0,
            },
            focus: Vec::new(),
            default_layout,
        }
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.root.children.is_empty()
    }

    // ---------------------------------------------------------------------
    // Consultas
    // ---------------------------------------------------------------------

    /// Todas as janelas, na ordem da árvore.
    #[cfg(test)]
    pub fn windows(&self) -> Vec<WindowId> {
        let mut out = Vec::new();
        collect_windows(&self.root, &mut out);
        out
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.path_of(id).is_some()
    }

    /// A janela em foco (se o foco está numa janela, não num container).
    pub fn focused_window(&self) -> Option<WindowId> {
        match self.node_at(&self.focus)? {
            Node::Window(id) => Some(*id),
            Node::Container(_) => None,
        }
    }

    /// Caminho (índices a partir da raiz) até a janela.
    pub fn path_of(&self, id: WindowId) -> Option<Vec<usize>> {
        let mut path = Vec::new();
        if find_path(&self.root, id, &mut path) {
            Some(path)
        } else {
            None
        }
    }

    /// O nó num caminho (`None` para o caminho vazio, que é a raiz).
    fn node_at(&self, path: &[usize]) -> Option<&Node> {
        let (last, parents) = path.split_last()?;
        let parent = container_at(&self.root, parents)?;
        parent.children.get(*last).map(|c| &c.node)
    }

    // ---------------------------------------------------------------------
    // Inserir e remover
    // ---------------------------------------------------------------------

    /// Põe uma janela nova logo depois do nó em foco, no mesmo container, e dá o foco
    /// a ela.
    pub fn insert(&mut self, id: WindowId) {
        if self.contains(id) {
            return;
        }
        // Foco numa janela: entra no container dela. Foco num container (depois de
        // `focus parent`) ou na raiz: entra dentro dele, no fim.
        let (parent_path, index) = match self.node_at(&self.focus) {
            Some(Node::Window(_)) => {
                let (last, parent) = self.focus.split_last().expect("foco numa janela tem caminho");
                (parent.to_vec(), last + 1)
            }
            Some(Node::Container(c)) => (self.focus.clone(), c.children.len()),
            None => (Vec::new(), self.root.children.len()),
        };
        let parent = container_at_mut(&mut self.root, &parent_path).expect("caminho do foco válido");
        insert_child(parent, index, Node::Window(id));
        let mut path = parent_path;
        path.push(index);
        self.set_focus_path(path);
    }

    /// Tira uma janela da árvore. O foco vai para o vizinho (como no i3).
    pub fn remove(&mut self, id: WindowId) {
        let Some(path) = self.path_of(id) else { return };
        let (last, parent_path) = path.split_last().expect("janela tem caminho");
        let had_focus = self.focused_window() == Some(id);
        let parent = container_at_mut(&mut self.root, parent_path).expect("pai existe");
        remove_child(parent, *last);
        self.cleanup();
        if had_focus || self.node_at(&self.focus).is_none() {
            // O vizinho: o que ficou no lugar, ou o anterior se era o último.
            let mut target = parent_path.to_vec();
            if let Some(c) = container_at(&self.root, &target)
                && !c.children.is_empty()
            {
                target.push((*last).min(c.children.len() - 1));
            }
            self.focus_deepest_from(target);
        }
    }

    // ---------------------------------------------------------------------
    // Foco
    // ---------------------------------------------------------------------

    pub fn focus_window(&mut self, id: WindowId) {
        if let Some(path) = self.path_of(id) {
            self.set_focus_path(path);
        }
    }

    /// `focus parent`: o foco sobe para o container que contém o nó atual.
    pub fn focus_parent(&mut self) {
        if !self.focus.is_empty() {
            self.focus.pop();
        }
    }

    /// `focus child`: desce para o filho que teve o foco por último.
    pub fn focus_child(&mut self) {
        if let Some(Node::Container(c)) = self.node_at(&self.focus) {
            if !c.children.is_empty() {
                let idx = c.focused.min(c.children.len() - 1);
                self.focus.push(idx);
            }
        } else if self.focus.is_empty() && !self.root.children.is_empty() {
            self.focus
                .push(self.root.focused.min(self.root.children.len() - 1));
        }
    }

    /// `focus left/right/up/down`. Primeiro tenta o irmão no container (abas e pilha
    /// trocam de aba assim); senão, a janela visível mais perto naquela direção.
    pub fn focus_dir(&mut self, dir: Dir, arranged: &Arrangement) {
        if let Some(path) = self.sibling_in_dir(dir) {
            self.focus_deepest_from(path);
            return;
        }
        let Some(current) = self.focused_window() else {
            return;
        };
        let Some(from) = arranged
            .windows
            .iter()
            .find(|(w, _)| *w == current)
            .map(|(_, r)| *r)
        else {
            return;
        };
        if let Some(target) = nearest_in_dir(from, dir, &arranged.windows) {
            self.focus_window(target);
        }
    }

    /// Caminho do irmão vizinho na direção, subindo até achar um container com a
    /// orientação certa (só para abas e pilha, onde o vizinho está escondido).
    fn sibling_in_dir(&self, dir: Dir) -> Option<Vec<usize>> {
        let mut path = self.focus.clone();
        while let Some(last) = path.pop() {
            let parent = container_at(&self.root, &path)?;
            let tabs = matches!(parent.layout, Layout::Tabbed | Layout::Stacked);
            if tabs && parent.layout.is_horizontal() == dir.is_horizontal() {
                let next = step(last, dir, parent.children.len())?;
                path.push(next);
                return Some(path);
            }
        }
        None
    }

    /// Foco no caminho dado e, se for um container, desce pelos filhos que tiveram o
    /// foco por último até chegar numa janela.
    fn focus_deepest_from(&mut self, mut path: Vec<usize>) {
        while let Some(Node::Container(c)) = self.node_at(&path) {
            if c.children.is_empty() {
                break;
            }
            path.push(c.focused.min(c.children.len() - 1));
        }
        if path.is_empty() && !self.root.children.is_empty() {
            path.push(self.root.focused.min(self.root.children.len() - 1));
            return self.focus_deepest_from(path);
        }
        self.set_focus_path(path);
    }

    /// Guarda o foco e anota em cada container do caminho qual filho está focado.
    fn set_focus_path(&mut self, path: Vec<usize>) {
        let mut container = &mut self.root;
        for &idx in &path {
            container.focused = idx;
            match &mut container.children[idx].node {
                Node::Container(c) => container = c,
                Node::Window(_) => break,
            }
        }
        self.focus = path;
    }

    // ---------------------------------------------------------------------
    // Layout e split
    // ---------------------------------------------------------------------

    /// `split h` / `split v`: a janela em foco vira um container com esse layout (a
    /// próxima janela aberta entra ao lado dela, dividindo na direção pedida).
    pub fn split(&mut self, layout: Layout) {
        let Some((last, parent_path)) = self.focus.split_last() else {
            self.root.layout = layout;
            return;
        };
        let (last, parent_path) = (*last, parent_path.to_vec());
        let parent = container_at_mut(&mut self.root, &parent_path).expect("pai existe");
        // Sozinha no container: basta mudar o layout dele (não cria nível novo).
        if parent.children.len() == 1 {
            parent.layout = layout;
            return;
        }
        let child = &mut parent.children[last];
        if let Node::Window(id) = child.node {
            child.node = Node::Container(Container {
                layout,
                children: vec![Child {
                    node: Node::Window(id),
                    weight: 1.0,
                }],
                focused: 0,
            });
            let mut path = parent_path;
            path.push(last);
            path.push(0);
            self.set_focus_path(path);
        } else if let Node::Container(c) = &mut child.node {
            c.layout = layout;
        }
    }

    /// `split toggle`: alterna entre h e v para a próxima divisão.
    pub fn split_toggle(&mut self) {
        let next = match self.parent_layout() {
            Layout::SplitH => Layout::SplitV,
            _ => Layout::SplitH,
        };
        self.split(next);
    }

    /// `layout splith|splitv|tabbed|stacking`: muda o container onde está o foco.
    pub fn set_layout(&mut self, layout: Layout) {
        let parent_path = self.focus_parent_path();
        if let Some(c) = container_at_mut(&mut self.root, &parent_path) {
            c.layout = layout;
        }
    }

    /// `layout toggle split`: splith ⇄ splitv (abas/pilha voltam para splith).
    pub fn toggle_split_layout(&mut self) {
        let next = match self.parent_layout() {
            Layout::SplitH => Layout::SplitV,
            _ => Layout::SplitH,
        };
        self.set_layout(next);
    }

    /// `layout toggle all`: passa por stacking → tabbed → splith → splitv.
    pub fn cycle_layout(&mut self) {
        let next = match self.parent_layout() {
            Layout::Stacked => Layout::Tabbed,
            Layout::Tabbed => Layout::SplitH,
            Layout::SplitH => Layout::SplitV,
            Layout::SplitV => Layout::Stacked,
        };
        self.set_layout(next);
    }

    /// Caminho do container que contém o foco (a raiz se o foco está nela).
    fn focus_parent_path(&self) -> Vec<usize> {
        match self.focus.split_last() {
            Some((_, parent)) => parent.to_vec(),
            None => Vec::new(),
        }
    }

    fn parent_layout(&self) -> Layout {
        container_at(&self.root, &self.focus_parent_path()).map_or(self.root.layout, |c| c.layout)
    }

    // ---------------------------------------------------------------------
    // Mover
    // ---------------------------------------------------------------------

    /// `move left/right/up/down`: troca a janela de lugar com o vizinho no container;
    /// na ponta do container, ela sai para o container de cima (como no i3).
    pub fn move_dir(&mut self, dir: Dir) {
        let Some(id) = self.focused_window() else { return };
        let Some((last, parent_path)) = self.focus.split_last() else {
            return;
        };
        let (last, parent_path) = (*last, parent_path.to_vec());
        let parent = container_at_mut(&mut self.root, &parent_path).expect("pai existe");

        // Mesma orientação e com vizinho: troca os dois de lugar.
        if parent.layout.is_horizontal() == dir.is_horizontal()
            && let Some(next) = step(last, dir, parent.children.len())
        {
            parent.children.swap(last, next);
            let mut path = parent_path;
            path.push(next);
            self.set_focus_path(path);
            return;
        }

        // Na ponta (ou orientação diferente): sobe um nível.
        if parent_path.is_empty() {
            // Já na raiz: a raiz ganha a orientação do movimento e o resto vira um
            // container só, ao lado da janela.
            if self.root.children.len() < 2 {
                return;
            }
            let child = remove_child(&mut self.root, last);
            let old_layout = self.root.layout;
            let rest = std::mem::take(&mut self.root.children);
            let rest_node = if rest.len() == 1 {
                rest.into_iter().next().expect("um filho").node
            } else {
                Node::Container(Container {
                    layout: old_layout,
                    children: rest,
                    focused: 0,
                })
            };
            self.root.layout = if dir.is_horizontal() {
                Layout::SplitH
            } else {
                Layout::SplitV
            };
            let (first, second) = if dir.is_backward() {
                (child, rest_node)
            } else {
                (rest_node, child)
            };
            self.root.children = vec![
                Child {
                    node: first,
                    weight: 0.5,
                },
                Child {
                    node: second,
                    weight: 0.5,
                },
            ];
            let idx = if dir.is_backward() { 0 } else { 1 };
            self.set_focus_path(vec![idx]);
            return;
        }

        let child = remove_child(parent, last);
        let (parent_idx, grand_path) = parent_path.split_last().expect("não é a raiz");
        let (parent_idx, grand_path) = (*parent_idx, grand_path.to_vec());
        let grand = container_at_mut(&mut self.root, &grand_path).expect("avô existe");
        let index = if dir.is_backward() {
            parent_idx
        } else {
            parent_idx + 1
        };
        insert_child(grand, index, child);
        self.cleanup();
        self.focus_window(id);
    }

    // ---------------------------------------------------------------------
    // Redimensionar
    // ---------------------------------------------------------------------

    /// `resize grow/shrink width/height N`: muda o peso do nó em foco (subindo até um
    /// container na orientação pedida). `amount` em pontos; `total` = tamanho do
    /// container naquela direção, para converter em fração.
    pub fn resize(&mut self, width: bool, amount: i32, arranged_area: Rect) {
        let mut path = self.focus.clone();
        while let Some(last) = path.pop() {
            let Some(parent) = container_at_mut(&mut self.root, &path) else {
                return;
            };
            let fits = match parent.layout {
                Layout::SplitH => width,
                Layout::SplitV => !width,
                _ => false,
            };
            if fits && parent.children.len() > 1 {
                let total = if width { arranged_area.w } else { arranged_area.h }.max(1) as f64;
                let delta = amount as f64 / total;
                change_weight(parent, last, delta);
                return;
            }
        }
    }

    // ---------------------------------------------------------------------
    // Arranjo (onde cada janela fica)
    // ---------------------------------------------------------------------

    /// Calcula onde ficam as janelas e as barras de título dentro de `area`.
    pub fn arrange(&self, area: Rect, m: Metrics) -> Arrangement {
        let mut out = Arrangement::default();
        let focus_path = self.focus.clone();
        let area = area.shrink(m.gap_outer);
        arrange_container(&self.root, area, m, Some(&focus_path), &mut out);
        out
    }

    /// Desfaz containers vazios e os de um filho só (o filho sobe um nível).
    fn cleanup(&mut self) {
        cleanup_container(&mut self.root);
        if self.node_at(&self.focus).is_none() {
            self.focus.clear();
        }
    }
}

// -------------------------------------------------------------------------
// Funções auxiliares (sem `self`, para ficarem simples de ler)
// -------------------------------------------------------------------------

fn collect_windows(c: &Container, out: &mut Vec<WindowId>) {
    for child in &c.children {
        match &child.node {
            Node::Window(id) => out.push(*id),
            Node::Container(inner) => collect_windows(inner, out),
        }
    }
}

fn find_path(c: &Container, id: WindowId, path: &mut Vec<usize>) -> bool {
    for (i, child) in c.children.iter().enumerate() {
        path.push(i);
        let found = match &child.node {
            Node::Window(w) => *w == id,
            Node::Container(inner) => find_path(inner, id, path),
        };
        if found {
            return true;
        }
        path.pop();
    }
    false
}

/// O container num caminho (vazio = a raiz). `None` se o caminho leva a uma janela.
fn container_at<'a>(root: &'a Container, path: &[usize]) -> Option<&'a Container> {
    let mut c = root;
    for &idx in path {
        match &c.children.get(idx)?.node {
            Node::Container(inner) => c = inner,
            Node::Window(_) => return None,
        }
    }
    Some(c)
}

fn container_at_mut<'a>(root: &'a mut Container, path: &[usize]) -> Option<&'a mut Container> {
    let mut c = root;
    for &idx in path {
        match &mut c.children.get_mut(idx)?.node {
            Node::Container(inner) => c = inner,
            Node::Window(_) => return None,
        }
    }
    Some(c)
}

/// Índice do vizinho na direção, se houver.
fn step(index: usize, dir: Dir, len: usize) -> Option<usize> {
    if dir.is_backward() {
        index.checked_sub(1)
    } else if index + 1 < len {
        Some(index + 1)
    } else {
        None
    }
}

/// Insere um filho dividindo o espaço igualmente (como o i3 faz com janela nova).
fn insert_child(c: &mut Container, index: usize, node: Node) {
    let n = c.children.len() as f64;
    let weight = if n == 0.0 { 1.0 } else { 1.0 / (n + 1.0) };
    // Os outros encolhem na mesma proporção para a soma continuar 1.
    for child in &mut c.children {
        child.weight *= 1.0 - weight;
    }
    let index = index.min(c.children.len());
    c.children.insert(index, Child { node, weight });
}

/// Tira um filho e devolve o espaço dele aos irmãos (proporcionalmente).
fn remove_child(c: &mut Container, index: usize) -> Node {
    let removed = c.children.remove(index);
    let rest: f64 = c.children.iter().map(|ch| ch.weight).sum();
    if rest > 0.0 {
        for child in &mut c.children {
            child.weight /= rest;
        }
    }
    if c.focused >= c.children.len() {
        c.focused = c.children.len().saturating_sub(1);
    }
    removed.node
}

/// Aumenta (ou diminui, com `delta` negativo) o peso de um filho, tirando dos outros.
/// Ninguém fica com menos de 5% do espaço.
fn change_weight(c: &mut Container, index: usize, delta: f64) {
    const MIN: f64 = 0.05;
    let n = c.children.len();
    let max = 1.0 - MIN * (n as f64 - 1.0);
    let old = c.children[index].weight;
    let new = (old + delta).clamp(MIN, max);
    let others_old = 1.0 - old;
    let others_new = 1.0 - new;
    for (i, child) in c.children.iter_mut().enumerate() {
        if i == index {
            child.weight = new;
        } else if others_old > 0.0 {
            child.weight = (child.weight * others_new / others_old).max(MIN);
        }
    }
}

fn cleanup_container(c: &mut Container) {
    let mut i = 0;
    while i < c.children.len() {
        if let Node::Container(inner) = &mut c.children[i].node {
            cleanup_container(inner);
            match inner.children.len() {
                0 => {
                    remove_child(c, i);
                    continue;
                }
                1 => {
                    // Container com um filho só: o filho ocupa o lugar dele.
                    let only = inner.children.remove(0).node;
                    c.children[i].node = only;
                }
                _ => {}
            }
        }
        i += 1;
    }
}

/// A janela mais perto de `from` na direção (pelo centro dos retângulos).
fn nearest_in_dir(from: Rect, dir: Dir, windows: &[(WindowId, Rect)]) -> Option<WindowId> {
    let (fx, fy) = from.center();
    let mut best: Option<(WindowId, i64)> = None;
    for (id, r) in windows {
        let (x, y) = r.center();
        let ahead = match dir {
            Dir::Left => r.x + r.w <= from.x,
            Dir::Right => r.x >= from.x + from.w,
            Dir::Up => r.y + r.h <= from.y,
            Dir::Down => r.y >= from.y + from.h,
        };
        if !ahead {
            continue;
        }
        // Distância na direção pedida pesa menos que o desvio para o lado.
        let (along, across) = if dir.is_horizontal() {
            (x - fx, y - fy)
        } else {
            (y - fy, x - fx)
        };
        let score = (along as i64).abs() + 2 * (across as i64).abs();
        if best.is_none_or(|(_, s)| score < s) {
            best = Some((*id, score));
        }
    }
    best.map(|(id, _)| id)
}

/// Divide `total` em partes pelos pesos, sem sobrar nem faltar ponto.
fn split_sizes(total: i32, weights: &[f64]) -> Vec<i32> {
    let sum: f64 = weights.iter().sum::<f64>().max(f64::EPSILON);
    let mut sizes = Vec::with_capacity(weights.len());
    let mut used = 0;
    let mut acc = 0.0;
    for w in weights {
        acc += w / sum;
        let end = (acc * total as f64).round() as i32;
        sizes.push(end - used);
        used = end;
    }
    if let Some(last) = sizes.last_mut() {
        *last += total - used;
    }
    sizes
}

/// O foco está dentro do filho `index` deste container?
fn focus_goes_into(focus: Option<&[usize]>, index: usize) -> Option<&[usize]> {
    match focus {
        Some([first, rest @ ..]) if *first == index => Some(rest),
        _ => None,
    }
}

fn arrange_container(c: &Container, area: Rect, m: Metrics, focus: Option<&[usize]>, out: &mut Arrangement) {
    let n = c.children.len();
    if n == 0 {
        return;
    }
    match c.layout {
        Layout::SplitH | Layout::SplitV => {
            let horizontal = c.layout == Layout::SplitH;
            let total = if horizontal { area.w } else { area.h } - m.gap_inner * (n as i32 - 1);
            let weights: Vec<f64> = c.children.iter().map(|ch| ch.weight).collect();
            let sizes = split_sizes(total.max(n as i32), &weights);
            let mut pos = if horizontal { area.x } else { area.y };
            for (i, (child, size)) in c.children.iter().zip(sizes).enumerate() {
                let r = if horizontal {
                    Rect::new(pos, area.y, size, area.h)
                } else {
                    Rect::new(area.x, pos, area.w, size)
                };
                pos += size + m.gap_inner;
                arrange_child(&child.node, r, m, focus_goes_into(focus, i), true, out);
            }
        }
        Layout::Tabbed | Layout::Stacked => {
            let t = m.title_height.max(1);
            let visible = c.focused.min(n - 1);
            // Títulos: numa linha (abas) ou um embaixo do outro (pilha).
            let header_h = if c.layout == Layout::Tabbed {
                t
            } else {
                t * n as i32
            };
            let tab_widths = split_sizes(area.w, &vec![1.0; n]);
            let mut tab_x = area.x;
            for (i, child) in c.children.iter().enumerate() {
                let rect = if c.layout == Layout::Tabbed {
                    let r = Rect::new(tab_x, area.y, tab_widths[i], t);
                    tab_x += tab_widths[i];
                    r
                } else {
                    Rect::new(area.x, area.y + t * i as i32, area.w, t)
                };
                let (window, inside) = match &child.node {
                    Node::Window(id) => (Some(*id), Vec::new()),
                    Node::Container(inner) => {
                        let mut ids = Vec::new();
                        collect_windows(inner, &mut ids);
                        (None, ids)
                    }
                };
                let focused = focus_goes_into(focus, i).is_some();
                out.titles.push(TitleBox {
                    rect,
                    window,
                    inside,
                    focused,
                });
            }
            let body = Rect::new(area.x, area.y + header_h, area.w, (area.h - header_h).max(1));
            for (i, child) in c.children.iter().enumerate() {
                if i == visible {
                    // A aba já é o título: a janela não ganha outra barra.
                    arrange_child(&child.node, body, m, focus_goes_into(focus, i), false, out);
                } else {
                    let mut hidden = Vec::new();
                    collect_node_windows(&child.node, &mut hidden);
                    out.hidden.extend(hidden);
                }
            }
        }
    }
}

fn collect_node_windows(node: &Node, out: &mut Vec<WindowId>) {
    match node {
        Node::Window(id) => out.push(*id),
        Node::Container(c) => collect_windows(c, out),
    }
}

/// Uma janela ganha a barra de título dela em cima (se `with_title`); um container
/// é arranjado por dentro.
fn arrange_child(
    node: &Node,
    r: Rect,
    m: Metrics,
    focus: Option<&[usize]>,
    with_title: bool,
    out: &mut Arrangement,
) {
    match node {
        Node::Window(id) => {
            let t = if with_title { m.title_height } else { 0 };
            if t > 0 {
                let focused = focus == Some(&[][..]);
                let rect = Rect::new(r.x, r.y, r.w, t);
                out.titles.push(TitleBox {
                    rect,
                    window: Some(*id),
                    inside: Vec::new(),
                    focused,
                });
            }
            out.windows
                .push((*id, Rect::new(r.x, r.y + t, r.w, (r.h - t).max(1))));
        }
        Node::Container(c) => arrange_container(c, r, m, focus, out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        w: 1000,
        h: 600,
    };
    const M: Metrics = Metrics {
        title_height: 20,
        gap_inner: 0,
        gap_outer: 0,
    };

    fn tree_with(ids: &[WindowId]) -> Tree {
        let mut t = Tree::new(Layout::SplitH);
        for id in ids {
            t.insert(*id);
        }
        t
    }

    fn rect_of(a: &Arrangement, id: WindowId) -> Rect {
        a.windows
            .iter()
            .find(|(w, _)| *w == id)
            .map(|(_, r)| *r)
            .expect("janela arranjada")
    }

    #[test]
    fn insert_splits_evenly() {
        let t = tree_with(&[1, 2, 3]);
        assert_eq!(t.windows(), vec![1, 2, 3]);
        assert_eq!(t.focused_window(), Some(3));
        let a = t.arrange(AREA, M);
        // 1000 / 3 = 333, 334, 333 (sem sobrar ponto); título de 20 em cima.
        assert_eq!(rect_of(&a, 1), Rect::new(0, 20, 333, 580));
        assert_eq!(rect_of(&a, 2), Rect::new(333, 20, 334, 580));
        assert_eq!(rect_of(&a, 3), Rect::new(667, 20, 333, 580));
        assert_eq!(a.titles.len(), 3);
        assert!(a.titles[2].focused && !a.titles[0].focused);
    }

    #[test]
    fn new_window_goes_after_focused() {
        let mut t = tree_with(&[1, 2, 3]);
        t.focus_window(1);
        t.insert(4);
        assert_eq!(t.windows(), vec![1, 4, 2, 3]);
    }

    #[test]
    fn split_v_then_insert() {
        let mut t = tree_with(&[1, 2]);
        t.split(Layout::SplitV); // a janela 2 vira container vertical
        t.insert(3); // entra embaixo da 2
        let a = t.arrange(AREA, M);
        assert_eq!(rect_of(&a, 1), Rect::new(0, 20, 500, 580));
        assert_eq!(rect_of(&a, 2), Rect::new(500, 20, 500, 280));
        assert_eq!(rect_of(&a, 3), Rect::new(500, 320, 500, 280));
    }

    #[test]
    fn remove_collapses_and_moves_focus() {
        let mut t = tree_with(&[1, 2]);
        t.split(Layout::SplitV);
        t.insert(3);
        t.remove(3);
        // O container vertical ficou com um filho só: desfeito.
        assert_eq!(t.root.children.len(), 2);
        assert!(matches!(t.root.children[1].node, Node::Window(2)));
        assert_eq!(t.focused_window(), Some(2));
        t.remove(2);
        t.remove(1);
        assert!(t.is_empty());
        assert_eq!(t.focused_window(), None);
    }

    #[test]
    fn tabbed_and_stacked() {
        let mut t = tree_with(&[1, 2, 3]);
        t.set_layout(Layout::Tabbed);
        let a = t.arrange(AREA, M);
        // Só a focada (3) aparece, abaixo da linha de abas.
        assert_eq!(a.windows, vec![(3, Rect::new(0, 20, 1000, 580))]);
        assert_eq!(a.hidden, vec![1, 2]);
        assert_eq!(a.titles[0].rect, Rect::new(0, 0, 333, 20));
        // Esquerda nas abas troca de aba.
        t.focus_dir(Dir::Left, &a);
        assert_eq!(t.focused_window(), Some(2));

        t.set_layout(Layout::Stacked);
        let a = t.arrange(AREA, M);
        assert_eq!(a.windows, vec![(2, Rect::new(0, 60, 1000, 540))]);
        assert_eq!(a.titles[1].rect, Rect::new(0, 20, 1000, 20));
        t.focus_dir(Dir::Down, &a);
        assert_eq!(t.focused_window(), Some(3));
    }

    #[test]
    fn focus_by_direction() {
        let mut t = tree_with(&[1, 2]);
        t.split(Layout::SplitV);
        t.insert(3);
        // 1 à esquerda; 2 em cima à direita; 3 embaixo à direita.
        let a = t.arrange(AREA, M);
        t.focus_dir(Dir::Up, &a);
        assert_eq!(t.focused_window(), Some(2));
        t.focus_dir(Dir::Left, &a);
        assert_eq!(t.focused_window(), Some(1));
        t.focus_dir(Dir::Left, &a); // nada à esquerda: fica
        assert_eq!(t.focused_window(), Some(1));
        t.focus_dir(Dir::Right, &a);
        assert!(matches!(t.focused_window(), Some(2) | Some(3)));
    }

    #[test]
    fn move_swaps_and_leaves_container() {
        let mut t = tree_with(&[1, 2, 3]);
        t.move_dir(Dir::Left);
        assert_eq!(t.windows(), vec![1, 3, 2]);
        assert_eq!(t.focused_window(), Some(3));
        // Dentro de um container vertical, mover para a direita sai dele.
        let mut t = tree_with(&[1, 2]);
        t.split(Layout::SplitV);
        t.insert(3);
        t.move_dir(Dir::Right);
        assert_eq!(t.windows(), vec![1, 2, 3]);
        assert_eq!(t.root.children.len(), 3);
        assert_eq!(t.focused_window(), Some(3));
    }

    #[test]
    fn move_at_root_changes_orientation() {
        let mut t = tree_with(&[1, 2, 3]);
        t.move_dir(Dir::Down);
        // A 3 fica embaixo; 1 e 2 continuam lado a lado em cima.
        assert_eq!(t.root.layout, Layout::SplitV);
        let a = t.arrange(AREA, M);
        assert_eq!(rect_of(&a, 3).y, 320);
        assert_eq!(rect_of(&a, 1).y, 20);
        assert_eq!(rect_of(&a, 2).y, 20);
    }

    #[test]
    fn resize_changes_weights() {
        let mut t = tree_with(&[1, 2]);
        t.resize(true, 100, AREA);
        let a = t.arrange(AREA, M);
        assert_eq!(rect_of(&a, 2).w, 600);
        assert_eq!(rect_of(&a, 1).w, 400);
        // Não passa do limite.
        t.resize(true, 5000, AREA);
        let a = t.arrange(AREA, M);
        assert_eq!(rect_of(&a, 1).w, 50);
        // Altura num container horizontal: nada muda.
        t.resize(false, 100, AREA);
        assert_eq!(t.arrange(AREA, M), a);
    }

    #[test]
    fn focus_parent_and_insert_into_container() {
        let mut t = tree_with(&[1, 2]);
        t.split(Layout::SplitV);
        t.insert(3);
        t.focus_parent(); // foco no container vertical (2, 3)
        assert_eq!(t.focused_window(), None);
        t.focus_parent(); // raiz
        assert!(t.focus.is_empty());
        t.focus_child();
        t.focus_child();
        assert_eq!(t.focused_window(), Some(3));
    }

    #[test]
    fn gaps() {
        let t = tree_with(&[1, 2]);
        let a = t.arrange(
            AREA,
            Metrics {
                title_height: 0,
                gap_inner: 10,
                gap_outer: 10,
            },
        );
        assert_eq!(rect_of(&a, 1), Rect::new(10, 10, 485, 580));
        assert_eq!(rect_of(&a, 2), Rect::new(505, 10, 485, 580));
        let a = t.arrange(
            AREA,
            Metrics {
                title_height: 0,
                gap_inner: 20,
                gap_outer: 0,
            },
        );
        assert_eq!(rect_of(&a, 1), Rect::new(0, 0, 490, 600));
        assert_eq!(rect_of(&a, 2), Rect::new(510, 0, 490, 600));
    }

    #[test]
    fn split_sizes_exact() {
        assert_eq!(split_sizes(10, &[1.0, 1.0, 1.0]), vec![3, 4, 3]);
        assert_eq!(split_sizes(100, &[0.25, 0.75]), vec![25, 75]);
        assert_eq!(split_sizes(7, &[1.0]), vec![7]);
    }
}
