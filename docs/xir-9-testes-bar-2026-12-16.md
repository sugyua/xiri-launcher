# XIR-9 fatia 8 — testes de `bar.rs` (ui-egui) — 2026-12-16

`crates/ui-egui/src/bar.rs` tinha 0 testes. Esta fatia adiciona 3 testes com o
harness do egui (clique de verdade, sem janela), sem mudar código de produção:

- **`view_toggle`**: dois quadrados de `CONTROL_H` lado a lado numa caixa só
  (grade primeiro, tabela encostada, mesma linha); clicar na tabela troca a
  vista, clicar de novo na vista escolhida mantém, clicar na grade volta.
- **`view_toggle` em pai right-to-left**: continua lendo grade, depois tabela
  (a ordem visual não inverte), e o clique segue trocando a vista.
- **`refresh_button`**: quadrado de `CONTROL_H` que reporta o clique quando
  livre; enquanto `busy` (spinner) ignora cliques; volta a reportar quando
  libera.

Limites: as cores/ícones desenhados (inversão do escolhido, hover, glifo ⟳)
são desenho do painter e ficam para conferência visual/snapshot; o que está
travado aqui é geometria, ordem e comportamento de clique.
`xiri_details.rs` continua sem teste unitário: é o desenho do drawer sobre o
estado inteiro do `LauncherUi`, então pede harness de integração, não unidade.
