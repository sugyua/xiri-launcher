# XIR-9 fatia 17 — testes de status.rs e distro.rs da crate core (2026-12-16)

`crates/core/src/status.rs` (o que mostrar no cartão: instalado × última
release) tinha 1 teste e `crates/core/src/distro.rs` (leitura do
`/etc/os-release` e formato de pacote da família) tinha 2. Os dois são lógica
pura, sem rede nem disco.

## Testes adicionados (7, só testes)

`status.rs` (1 → 5):

- `status_without_a_version_on_either_side_never_promises_up_to_date`: não
  instalado com a consulta falhando é `Unavailable` (não `Checking`); instalado
  com a última release pendente, falhando ou inexistente é `Installed`;
  release encontrada sem versão legível, dos dois lados, também; e para uma
  cópia instalada a ausência de asset não esconde o veredito (versão mais nova
  sem asset continua `UpdateAvailable`, mesma versão continua `UpToDate`).
- `only_the_launcher_managed_sources_can_be_updated_by_the_launcher`: as 9
  origens com rótulo próprio e quem o launcher pode atualizar sozinho
  (Launcher, MacApp, Msi e AppImage sim; Deb, Rpm, Pacman, Flatpak e Binary
  não — pacote do sistema é do gerenciador do sistema).
- `is_installed_only_for_the_three_installed_statuses`: os 7 status.
- `installed_record_round_trips_and_old_records_without_package_still_load`:
  round-trip JSON do `Installed`, registro antigo sem o campo `package`
  carrega com `None`, versão ilegível é `null`, e origem desconhecida
  (`Snap`) é erro, não chute.

`distro.rs` (2 → 5):

- `parse_os_release_tolerates_the_shapes_real_files_take`: espaços em volta do
  `=`, aspas simples, comentário com `=` dentro, linha sem `=`, chave
  desconhecida, tabs no `ID_LIKE`, arquivo CRLF, chave repetida valendo a
  última (e `ID_LIKE=` vazio limpando) e `=` dentro de valor citado de outra
  chave.
- `every_known_family_maps_to_its_package_format`: todas as famílias
  (debian/ubuntu; fedora/rhel/centos/suse/sles/opensuse*; arch e derivados) e
  os quase-erros que não são família (`archlinux`, `ubuntu22`, `suse-leap`,
  nixos/gentoo/alpine/void/vazio → `None`, ou seja, AppImage).
- `the_id_wins_over_id_like_and_the_first_known_like_wins`: o `ID` manda
  mesmo se o `ID_LIKE` nomeia outra família (um sistema .rpm nunca vai para o
  apt); `ID` desconhecido ou vazio cai para o `ID_LIKE` na ordem, pulando
  desconhecidos.

## Prova

- Prova por mutação no CI: registrada no PR desta fatia; mutação revertida
  antes do merge, diff final só testes + este relatório.
- Limite: nada aqui exercita a leitura real de `/etc/os-release` nem a
  detecção de cópias instaladas — isso é da crate `native`; esta fatia cobre
  só a decisão pura a partir dos dados já lidos.
