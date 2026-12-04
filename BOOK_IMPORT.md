# Importação de Livros, PDFs Pessoais e Pacotes (`BOOK_IMPORT.md`)

Este guia documenta os fluxos suportados para trazer literatura enxadrística ao **ChessForge Interactive Books** preservando direitos autorais, estabilidade de memória e paridade entre **Windows** e **Android**.

---

## 1. Princípio Operacional: Processamento no Desktop, Consumo Leve no Mobile

- O processamento, conversão de notação com revisão humana e empacotamento de acervos podem ser realizados no **Windows** ou por ferramentas de desenvolvimento, gerando arquivos compactos **`cf-book-pack-v1` (`.json`)**.
- O **Android** instala diretamente o pacote `cf-book-pack-v1` já validado (em milissegundos, 100% offline), **sem precisar reexecutar extração pesada de documentos**.
- Nunca carregue múltiplos PDFs extensos simultaneamente: importe e vincule um documento por vez.

---

## 2. Fluxo A — Instalar ou Importar Pacote Autorizado (`cf-book-pack-v1`)

1. Abra a aba **`Livros`** → clique em **Instalar / Exportar Pacote (`cf-book-pack-v1`)**.
2. Para testar o pacote demonstrativo original, clique em **Carregar Pacote Demonstrativo Original** (ou cole o conteúdo de um arquivo `.json` autorizado).
3. Clique em **Validar e Instalar Pacote JSON**.
4. O ChessForge verifica o hash SHA-256, audita permissões/citações, revalida cada FEN e variante em `cozy-chess`, grava a auditoria em `book_import_jobs` e disponibiliza o livro offline imediatamente.
5. Desinstalar um pacote remove-o apenas da lista ativa (`is_installed = 0`), preservando integralmente `book_progress`, `book_annotations`, `book_attempts` e `book_review_schedule`.

---

## 3. Fluxo B — Modo 1: Leitura Acompanhada com PDF Pessoal Legítimo

Quando o usuário possui um exemplar PDF pessoal legitimamente obtido de uma obra comercial ou apostila própria:

1. Abra um livro na aba **`Livros`** (ou um caderno temático correspondente) e selecione **`Modo 1 — Leitura acompanhada`**.
2. Selecione um PDF já presente na sua Biblioteca Privada ou carregue um novo arquivo `.pdf` local:
   - **Verificação anti-DRM:** arquivos com dicionário `/Encrypt` (senha/DRM) são recusados imediatamente com mensagem explicativa; o ChessForge jamais contorna proteções de acesso.
   - **Privacidade local (`private_local_only`):** o PDF permanece exclusivamente no armazenamento local do dispositivo e é bloqueado contra exportação em pacotes públicos.
3. Informe a **Página física do PDF**, a **Página impressa**, o **Identificador do diagrama** e, opcionalmente, a **FEN do diagrama**:
   - Marque apenas os metadados efetivamente explícitos na fonte (`Direitos de roque`, `En passant`, `Número do lance`). O que não estiver marcado é registrado honestamente como `partial_metadata` sem inventar dados ausentes.
4. Caso a obra utilize notação descritiva histórica (`1. P-K4 P-K4` ou `1. P-4R P-4R`) ou figurinhas, utilize o **Conversor de Notação com Revisão Humana** na aba `Biblioteca` (preferindo sempre arquivos `.pgn` quando disponíveis) e vincule a sequência revisada.

---

## 4. Fluxo C — Transporte de Progresso e Notas entre Windows e Android

1. Em **Configurações** → **Backup Portátil (`cf-backup-v1`)**, exporte um arquivo `.cfbackup` (opcionalmente criptografado com senha via Argon2id + XChaCha20-Poly1305).
2. No outro dispositivo (Windows ou Android), instale os pacotes `cf-book-pack-v1` correspondentes e aplique o `.cfbackup` em modo **Mesclar** ou **Restaurar**.
3. Todo o progresso de leitura, atividades, conceitos dominados/deficientes, notas pessoais, variantes próprias, ponto exato de retomada (`last_unit_id`, `last_ply`, `last_physical_pdf_page`) e fila **FSRS-5** serão sincronizados localmente.
