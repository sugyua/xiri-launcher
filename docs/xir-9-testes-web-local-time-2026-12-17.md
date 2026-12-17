# XIR-9 fatia 41 — testes do web.rs e do offset wasm do local_time.rs (2026-12-17)

## O que faltava

- `apps/xiri-launcher-web/src/web.rs` tinha 0 testes e só compila para
  `wasm32` (`mod web` é `#[cfg(target_arch = "wasm32")]`), então a lógica pura
  dele — ler `?lang=xx` do endereço e reconhecer o sistema/CPU do visitante
  pelo user agent — nunca era exercitada por `cargo test` no nativo.
- A conversão do offset do navegador em `crates/ui-egui/src/local_time.rs`
  (minutos a oeste de UTC → segundos a leste) também só existia no caminho
  wasm, sem teste.

## O que mudou

- Novo `apps/xiri-launcher-web/src/visitor.rs` com as duas funções puras
  (`lang_tags_from_href`, `platform_from_user_agent`), incluído por
  `main.rs` em `wasm32` e em teste (`#[cfg(any(target_arch = "wasm32", test))]`).
  `web.rs` passa a chamá-las; o resto do backend do navegador não muda.
- `offset_from_west_minutes` extraída em `local_time.rs` com o mesmo
  `cfg(any(wasm32, test))`; o caminho wasm chama a função extraída.

## Correções que os testes expuseram

- **Celular/tablet ganhava download de desktop**: o user agent do iPhone diz
  "like Mac OS X" e caía em macOS; o do Android diz "Linux" e caía em Linux;
  Windows Phone caía em Windows. Agora iPhone/iPad/iPod/Android/Windows
  Phone retornam nenhuma plataforma (sem download errado oferecido).
- **Linux 32 bits lia como x64**: `i686`/`i386` no user agent agora mapeiam
  para `Arch::X86` (antes só ARM64/RISC-V eram reconhecidos, o resto era x64).
- **Fragmento vazava para a tag de idioma**: `?lang=pt#secao` produzia a tag
  `pt#secao`, e `#secao?lang=ru` era lido como query. Agora o fragmento é
  cortado antes de procurar a query.

## Testes

- `visitor.rs`: 0 → 4 testes (ordem das tags `lang`, fragmento, matriz de
  desktops Windows/macOS/Linux/FreeBSD × x64/x86/ARM64/RISC-V, celulares e
  sistemas desconhecidos sem plataforma).
- `local_time.rs`: 2 → 3 testes (conversão oeste→leste: Tóquio, Nova York,
  Índia +5:30, arredondamento, limite de um dia, NaN/infinito → UTC).
- Prova local isolada (stub dos tipos do core): 4/4 + 1/1 verdes; sem a
  guarda mobile, o teste reprova com iPhone → `Some(macOS, x64)`, que era o
  comportamento anterior. `rustfmt --check` com o `rustfmt.toml` do repo limpo.

## Limite

O restante do `web.rs` (fetch do catálogo/releases, `WebBackend`, entrada
eframe) continua sem teste direto: depende de `web_sys`/rede e só roda no
navegador. A lógica pura dele agora está coberta; o encanamento wasm é
conferido pela compilação do CI.
