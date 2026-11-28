# clover — instruções para agentes

Antes de qualquer etapa, leia (e releia a cada etapa) **todos** os arquivos de `agents/`.
O `agents/CONTEXT.md` é o DNA do projeto e a regra maior.

@agents/CONTEXT.md
@agents/DECISIONS.md

## Fluxo de trabalho (regras 10–13 do CONTEXT)

1. Reler `agents/*.md`.
2. Implementar a subetapa do `agents/PLAN.md`.
3. Rodar `tools/check.sh` (fmt, clippy, testes). Só seguir com tudo passando.
4. Subir a versão no `Cargo.toml` do workspace (`0.<etapas concluídas>.<mudança>`, decisão D6), anotar no `CHANGELOG.md`.
5. Marcar a subetapa no `agents/PLAN.md` e registrar a auditoria em `agents/COMPLETED.md`.
6. Lições novas em `agents/NOTES.md`.
7. Commit com a versão no título: `Descrição curta (v0.MINOR.PATCH)`.

## Regras rápidas

- **Regra 18 — código legível para iniciantes em Rust** (detalhes em D11): funções
  curtas, lógica pura testada separada do Smithay, sem macros/genéricos desnecessários,
  nomes claros, comentar o porquê. Na dúvida, o jeito mais simples.
- Documentação para o usuário: `DEVELOPMENT.md` (como rodar, testar, mudar). Atualizar
  quando mudar o jeito de rodar/testar ou a estrutura de pastas.

- Comentários, commits e docs internos em **português do Brasil**; o produto (interface,
  binários, chaves do `config.lua`) em **inglês**.
- Visual flat Windows 10 sem efeitos: sem degradê, transparência, sombra ou animação.
- Nada copiado da Microsoft (fontes, ícones, imagens).
- Não tocar em `~/.config/clover` nos testes: use `CLOVER_CONFIG`.
- **Testes sem tela** (regra 17): `tools/ui-test.py` (já incluído no `tools/check.sh`).
  Nunca abrir o `--winit` para testar: ele mostra uma janela na tela do usuário.
- Ver o clover durante o desenvolvimento (o usuário): `cargo run -p clover -- --winit -c clover-testclient`.
