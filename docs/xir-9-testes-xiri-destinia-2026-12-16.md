# XIR-9 fatia 10 — testes dos controles de atualização (`xiri_destinia.rs`)

Data: 2026-12-16. Tarefa XIR-9 do backlog (testes das crates centrais), fatia 10:
`crates/ui-egui/src/xiri_destinia.rs` tinha 0 testes.

## O que foi adicionado

Só testes (+ este relatório); nenhum código de produção alterado no diff final.
Um backend falso que registra os comandos enviados e um host falso com pasta
pré-escolhida montam um `LauncherUi` de verdade e o harness do `egui_kittest`
desenha os dois controles (a primeira frame só anexa ao contexto do harness,
como no shell real: fontes existem a partir da frame seguinte).

Cinco testes:

1. `without_manage_apps_nothing_is_drawn_or_sent` — sem `manage_apps`, nenhum
   dos dois controles é desenhado e nenhum comando sai, mesmo com release do
   Destinia já conhecida.
2. `checking_sends_forced_commands_and_marks_destinia_busy` — "Verificar
   atualização do Xiri" envia `CheckForUpdates { force: true }`; sem resposta
   e sem pasta, os textos dizem isso e instalar não é oferecido; "Verificar"
   envia `DestiniaCheck`, marca `destinia_busy` e o botão some.
3. `a_launcher_update_installs_on_click_unless_a_job_is_running` — com release
   nova, aparece "Nova versão: 9.9.9" e o clique envia `UpdateLauncher`; com
   job em andamento, a fase substitui o botão (sem envio duplicado).
4. `destinia_install_needs_the_separate_confirmation` — o primeiro clique só
   abre a confirmação (versão e destino visíveis); cancelar não envia nada;
   confirmar envia `DestiniaInstall` com pasta e tag e marca ocupado.
5. `picking_a_folder_persists_it_and_errors_block_installing` — "Escolher
   pasta" grava a pasta nas configurações; erro de consulta e estado ocupado
   bloqueiam o botão de instalar mesmo com pasta (e release) prontos.

## Prova

- Prova por mutação no CI: o clique em "Baixar e instalar atualização" sem
  abrir a confirmação (`destinia_confirm = true` → `false`, commit temporário)
  reprovou o job windows; a mutação foi revertida antes do merge e o CI
  voltou a verde.
- Clone local não usado nesta conta (checagem de risco de execução); a prova
  é o CI do PR (windows + fmt/clippy + Non-Windows + packaging-lint).

## Limites

- Os textos destes controles são fixos em português no código de produção
  (não passam pelo `t(...)`); os testes afirmam a redação atual.
- O seletor de pasta real do sistema é do host; aqui ele é falso.
