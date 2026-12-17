# XIR-9 fatia 44 — testes do xtask/src/main.rs (2026-12-17)

## O que faltava

`xtask/src/main.rs` (despacho do `cargo xtask`, pipeline `ci`, checagem
`wasm`) tinha 0 testes — era o último módulo do xtask sem cobertura depois
das fatias de `ico`/`icns` (40), `version` (42) e `local` (43). O despacho, os
resumos impressos, a raiz do workspace e a escolha do programa cargo não
tinham cobertura — e os testes novos expuseram divergências reais:

## Correções que os testes expuseram

- **`cargo xtask ci <qualquer coisa>` e `cargo xtask wasm <...>` ignoravam o
  argumento extra em silêncio**: uma invocação digitada errada rodava o
  pipeline inteiro e ainda reportava sucesso. Agora `ci`/`wasm` recusam
  argumento extra (`unknown argument ... for ...` + usage), como os demais
  comandos já validavam os seus.
- **`$CARGO` vazio ou só com espaços quebrava todo spawn**: o programa virava
  `""` e cada passo falhava com um "failed to spawn" genérico. Agora vazio/
  branco cai para `cargo`, como quando a variável não existe.

## Testes

- `main.rs`: 0 → 4 testes (despacho exato de todos os comandos + ajuda +
  desconhecidos com usage; rejeição de argumento extra em `ci`/`wasm`;
  `root_from` e `cargo_program`; resumos `wasm`/`ci` de sucesso e falha
  byte a byte, incluindo contagem de crates que falharam).
- A lógica pura foi extraída sem mudar a saída: `parse_action`,
  `root_from`, `cargo_program`, `wasm_report`/`wasm_failure` e
  `ci_failure_summary`/`ci_success_summary` imprimem exatamente o mesmo
  texto de antes.
- Prova local isolada (stubs dos módulos irmãos): 4/4 verdes; mutação
  revertendo as duas correções reprova 2 dos 4 testes.
  `rustfmt --check` com o `rustfmt.toml` do repo limpo.

## Limite

`cmd_ci`/`cmd_wasm` de ponta a ponta (spawn de cargo, alvo wasm instalado)
continuam sem teste direto: dependem do toolchain e do workspace inteiro.
A fatia cobre o despacho e tudo que é impresso/decidido a partir dos
resultados.
