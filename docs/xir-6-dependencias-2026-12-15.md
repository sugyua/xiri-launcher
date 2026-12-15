# XIR-6 — Auditoria de dependências (2026-12-15)

Método: varredura do `Cargo.lock` da `main` (587 pacotes, todas as
plataformas) contra a base RustSec (advisory-db, commit `08315c0` de
2026-12-15) — a mesma base que o `cargo audit` consulta. O binário
`cargo audit` não estava instalado no ambiente do ciclo; a varredura
reproduz a lógica dele (versão dentro da faixa vulnerável, fora de
`patched`/`unaffected`). Os PRs do Dependabot #1 (actions) e #2
(cargo) estavam com base de outubro e **conflitam** com a `main`
atual (`update-branch` → 422), por isso foram substituídos por PRs
separados por grupo, como pede o aceite da XIR-6.

## Vulnerabilidades encontradas e corrigidas neste PR

| Pacote | Antes | Depois | Avisos |
|---|---|---|---|
| zip | 8.6.0 | 9.0.5 | RUSTSEC-2026-0367/0368/0369/0429/0545/0546/0547/0548 (escalação de privilégio, DoS, crypto) — exige `zip = "9"` no `crates/native/Cargo.toml`; entra `nix 0.31.3` como dependência nova (macOS/BSD) |
| rustls | 0.23.45 | 0.23.49 | RUSTSEC-2026-0346/0347/0348/0349 (crypto-failure, DoS) |
| rustls-webpki | 0.103.15 | 0.103.17 | RUSTSEC-2026-0382 (crypto-failure) |
| serde_json | 1.0.151 | 1.0.157 | RUSTSEC-2026-0649/0650/0659 — o PR #2 ia só até 1.0.154, **insuficiente** (correção é ≥1.0.157) |
| tokio | 1.53.2 | 1.53.4 | RUSTSEC-2026-0386 (memory-corruption) |
| url | 2.5.8 | 2.5.9 | RUSTSEC-2026-0592 (DoS); puxa `form_urlencoded` 1.2.2→1.2.3 |
| rustix | 1.1.5 | 1.1.6 | RUSTSEC-2026-0486 |
| webpki-root-certs | 1.0.9 | 1.0.12 | RUSTSEC-2026-0383 (crypto-failure) |
| plist | 1.10.1 | 1.10.5 | sem aviso; patch do grupo cargo do PR #2 |
| winresource | 0.1.31 | 0.1.34 | sem aviso; patch do grupo cargo do PR #2 |

Adaptação de código: no zip 9, `ZipFile::name()` retorna `Result<Cow<str>, ZipError>` — 6 pontos em `destinia_updates.rs`, `portable.rs` e `xiri_package.rs` passaram a propagar o erro. Checksums e conjuntos de dependências conferidos no crates.io;
nenhum conjunto de dependências mudou além do `nix` do zip 9.
Revarredura do lock novo: **zero vulnerabilidades**; restam só os
avisos informativos abaixo.

## Avisos informativos restantes (sem correção em patch)

- `glib 0.18.5` — RUSTSEC-2024-0429 (unsound em
  `VariantStrIter`, função que o Xiri não chama diretamente). Vem da
  pilha GTK (`gtk`/`libappindicator` via tray no Linux). Corrigir
  exige subir a pilha gtk-rs inteira (glib ≥0.20) — grupo próprio,
  com teste no Linux.
- `proc-macro-error 1.0.4` — RUSTSEC-2024-0370 (unmaintained), via
  `glib-macros`/`gtk3-macros`; sai junto com a pilha GTK acima.
- `zvariant`/`zvariant_derive 5.15.0` e `zbus_names 4.3.4` —
  RUSTSEC-2026-0370/0371/0372 (unmaintained): foram incorporados ao
  `zbus 6`. Migrar `zbus 5 → 6` é grupo próprio (D-Bus no Linux).

## Grupos que ficam para PRs próprios

- **Actions** (substitui o PR #1): `actions/checkout` v4→v7 e
  `actions/upload-artifact` v4→v7 em **todas** as ocorrências (o
  PR #1 só cobria 2 linhas do workflow de outubro) +
  `.github/dependabot.yml`, que não existia no repo.
- **Majors de cargo** (resto do PR #2): egui/eframe/egui_extras/
  egui_kittest 0.36→0.37, `dirs` 6→7, `sha2` 0.10→0.11,
  `skrifa` 0.44→0.48, `tray-icon` 0.25→0.26, `winreg` 0.55→0.56.
  Sem avisos de segurança; são bumps com API nova e precisam de
  adaptação de código + CI verde em PR separado — não entraram aqui
  para não misturar com a correção de segurança.
