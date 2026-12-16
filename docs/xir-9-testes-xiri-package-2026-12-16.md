# XIR-9 fatia 16 — testes do xiri_package.rs (2026-12-16)

`crates/native/src/xiri_package.rs` (extração verificada de pacotes portáteis e
validação do pacote contra o manifesto remoto, só Windows) tinha 0 testes
unitários; os 3 testes de integração em `crates/native/tests/xiri_package.rs`
cobriam traversal, colisão de caixa, extração válida e caminho PowerShell.

## Testes adicionados (7, só testes)

- `a_file_cannot_also_be_a_directory_whichever_comes_first`: arquivo usado
  como diretório é rejeitado nas duas ordens ("Arquivo usado como diretório"
  e "Conflito entre arquivo e diretório"), pasta duplicada em outra caixa
  (`bin/` × `BIN/`) colide, e pasta + conteúdo extrai normalmente. Toda
  rejeição de preflight é conferida com o destino ainda vazio.
- `a_symlink_entry_is_rejected_before_writing`: entrada symlink de verdade (`add_symlink`; `unix_permissions(0o120777)`
  não serve — o writer mascara o modo de arquivo regular para 0o777)
  apontando para fora é rejeitada antes de escrever.
- `a_zip_bomb_entry_hits_the_compression_ratio_limit`: 1 MB de zeros em
  deflate bate no teto de razão de compressão de 200x.
- `extraction_never_overwrites_a_file_already_there`: com `app.exe` já no
  destino, a extração falha no `create_new` e o original fica intacto; o que
  vinha antes no ZIP já foi escrito (o preflight não tem como saber do
  choque) — comportamento registrado, não alterado.
- `an_empty_archive_extracts_nothing_and_garbage_is_not_an_archive`.
- `validate_package_needs_the_bundled_manifest_to_match_the_remote_one`: sem
  `xiri.json` na raiz, manifesto embutido divergente do remoto, os dois lados
  sem entrada Windows e manifesto acima de 64 KiB são recusados com as
  mensagens exatas.
- `validate_package_needs_a_real_entry_file_inside_the_package`: entrada
  ausente e pasta com o nome da entrada são recusadas; entrada real aninhada
  (`bin/app.exe`) valida e fica dentro da raiz canonizada do pacote.

## Prova

- Prova por mutação no CI: remover a guarda `file.is_symlink()` reprovou o
  job windows; guarda restaurada antes do merge, diff final só testes + este
  relatório.
- Limite: os tetos de 20.000 entradas e 4 GiB totais não são exercitados
  (fixtures grandes demais para o CI); a razão de compressão cobre o caminho
  do limite de extração.
