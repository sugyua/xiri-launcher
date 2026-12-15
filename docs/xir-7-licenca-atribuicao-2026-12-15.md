# XIR-7 — Conformidade de licença/atribuição (2026-12-15)

Checklist do aceite: `LICENSE-*`/`NOTICE`/`ATTRIBUTION.md` × código atual e
declaração no `Cargo.toml` conferidos; divergências corrigidas ou reportadas.
Árvore conferida: `main` com 231 arquivos.

## Conferido e consistente

| Item | Estado |
|---|---|
| `Cargo.toml` raiz | `[workspace.package] license = "MIT OR Apache-2.0"`; os 6 membros (`apps/xiri-launcher`, `apps/xiri-launcher-web`, `crates/core`, `crates/native`, `crates/ui-egui`, `xtask`) usam `license.workspace = true` e `publish = false` |
| `LICENSE-MIT` | Texto MIT padrão, copyright do upstream (ArtCraft Team e contribuidores) preservado |
| `LICENSE-APACHE` | Texto Apache 2.0 padrão |
| Detecção do GitHub | Apache-2.0 (só um dos dois arquivos é detectado; a declaração dupla vale pelo `Cargo.toml` + `NOTICE`) |
| `packaging/linux/*.metainfo.xml.in` | `project_license` = `MIT OR Apache-2.0`, `metadata_license` = `CC0-1.0` |
| Fontes | Inter/Archivo/Geist Mono com OFL 1.1 ao lado (`assets/fonts/OFL-*.txt`) e linhas no `ATTRIBUTION.md`/`NOTICE` |
| Ícones Craft (`assets/app-icons/*craft.png`, 13) | Linha por ícone no `ATTRIBUTION.md`, MIT OR Apache-2.0 de cada app |
| Ícone/identidade Xiri | `assets/xiri/*` e `assets/app-icon/` com `LICENSE.txt` próprio (MIT OR Apache-2.0, sugyua) |
| README | Seção "Publicação" aponta para `NOTICE` e `ATTRIBUTION.md` |

## Divergências corrigidas neste PR

1. `ATTRIBUTION.md` ainda descrevia o upstream como estado atual: ícone do app
   como marca "A" do ArtCraft, screenshots `artcraft-launcher-*.png`, linhas
   para `docs/brand/*` (pasta removida — nenhum arquivo dela resta na árvore)
   e ícones sociais "linking to ArtCraft's accounts". Linhas reescritas para o
   estado Xiri, com a marca upstream registrada como removida/histórica.
2. `assets/app-icons/destinia-original.png` não tinha linha no
   `ATTRIBUTION.md` nem no `NOTICE` — e é o único asset explicitamente fora do
   MIT/Apache (arte original do jogo, direitos dos titulares originais).
   Linha e parágrafo adicionados, apontando para `DESTINIA_SOURCE.md`.
3. `NOTICE` omitia Discord/GitHub (Simple Icons CC0) e o globo do Lucide
   (ISC) da lista de ícones sociais. Lista completada.
4. `packaging/macos/dmg/background.svg` ligava
   `../../../docs/brand/artcraft-mark-black.svg`, arquivo removido — a fonte
   do fundo do DMG estava quebrada. Agora liga `assets/xiri/mark.svg`;
   README do DMG atualizado.
5. Comentários em `crates/ui-egui/src/icons.rs` chamavam o logo/marca Xiri de
   "ArtCraft wordmark/mark, trademark, docs/brand/LICENSE-brand.txt".
   Comentários corrigidos (só comentário; nenhum comportamento muda).

## Divergências reportadas (não corrigidas aqui)

- **`packaging/macos/dmg/background.tiff` ainda mostra a marca do ArtCraft**,
  renderizada antes da troca de identidade. Regenerar exige `resvg` +
  `generate.py` (roteiro no README do DMG), indisponível neste ambiente.
  Registrado no `NOTICE`, no `ATTRIBUTION.md` e no README do DMG: regenerar
  antes de qualquer release macOS. É o único resíduo da marca upstream na
  árvore.
- **Licenças das dependências Rust não estão listadas.** O binário compila as
  crates do `Cargo.lock`, mas não há lista de licenças de terceiros do código
  (só dos assets). Recomendado gerar com `cargo-about`/`cargo-deny` e versionar
  o resultado (ex.: `THIRD_PARTY_LICENSES.html`) junto da XIR-6 (auditoria de
  dependências), que já vai rodar `cargo audit`.
- `assets/social/README.md` ainda diz que os logos linkam "ArtCraft's own
  accounts" e que o globo "stands for ArtCraft's website" — texto do upstream;
  os ícones hoje servem às páginas dos apps do catálogo. Correção cosmética,
  pode ir junto de uma próxima edição desse arquivo.
