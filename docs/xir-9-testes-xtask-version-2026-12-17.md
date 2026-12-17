# XIR-9 fatia 42 — testes do xtask/src/version.rs (2026-12-17)

## O que faltava

`xtask/src/version.rs` é a fonte única da versão do workspace
(`cargo xtask version [set X.Y.Z]` lê e reescreve o `[workspace.package]`
do `Cargo.toml` raiz), mas tinha só 5 testes, todos na grafia canônica:
cabeçalho exato `[workspace.package]`, valor entre aspas duplas e nada
mais na linha.

## Correções que os testes expuseram

- **Grafia TOML válida era recusada ou lida errada**: cabeçalho com
  espaços (`[ workspace . package ]`), comentário no cabeçalho, chave
  entre aspas (`"version" = …`) e valor literal (`version = '1.2.3'`)
  não eram reconhecidos — o último era lido com as aspas simples dentro
  do valor. Comentário depois do valor (`version = "1.2.3" # nota`)
  vazava para dentro da versão lida. Agora a leitura aceita essas
  grafias e recusa valor sem aspas, sem fechar, vazio ou com lixo
  depois do valor, em vez de chutar.
- **`version set` apagava indentação e comentário** da linha da versão:
  a linha era reescrita do zero. Agora só o valor muda; indentação e
  comentário final ficam.
- **Pré-release com zero à esquerda passava**: `1.0.0-01` e
  `1.0.0-rc.01` eram aceitos, mas o semver proíbe zero à esquerda em
  identificador numérico de pré-release (`1.0.0-0` e `1.0.0-00a`
  continuam válidos).

## Testes

- `version.rs`: 5 → 8 testes (grafias TOML e recusas, preservação de
  indentação/comentário sem quebra final, zero à esquerda no
  pré-release). Os 5 anteriores seguem verdes sem alteração.
- Prova local isolada (stubs de `root`/`cargo`/`run`): 8/8 verdes;
  os 3 testes novos rodados contra o código anterior falham os 3
  (5 antigos passam), que era o comportamento de antes.
  `rustfmt --check` com o `rustfmt.toml` do repo e clippy isolado
  limpos.

## Limite

A forma pontilhada (`[workspace]` + `package.version = "…"`) continua
não reconhecida: reescrevê-la como `version = …` dentro de
`[workspace]` mudaria o significado, então ela segue fora — o erro
nomeia o que falta. O `run()` (escrita atômica + `cargo update`)
continua sem teste direto: depende do cargo e do manifesto real.
