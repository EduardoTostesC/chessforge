# Segurança e privacidade

A versão atual funciona localmente e armazena os dados na pasta do aplicativo, com a proteção oferecida pela conta Windows. O banco SQLite usa armazenamento comum de arquivos. Esta etapa não armazena credenciais.

A janela usa política de conteúdo restrita (`default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost`; `'unsafe-inline'` em estilos atende às proporções dinâmicas da barra de avaliação e da barra WDL) e as capacidades nativas se limitam aos diálogos de abertura e salvamento necessários para selecionar a engine, importar bases PGN/puzzles e exportar/importar backups portáteis (`dialog:allow-open`, `dialog:allow-save`). O código inicia o executável selecionado com permissões do usuário, em processo separado (`CREATE_NO_WINDOW`, sem shell), com validação independente em Rust de FEN, sequência de lances UCI (`PositionHistory`) e limites de busca. Selecione um executável proveniente de uma fonte confiável.

## Backup portátil e criptografia (`cf-backup-v1`)

O subsistema de intercâmbio entre Windows e Android ([BACKUP_FORMAT.md](BACKUP_FORMAT.md)) utiliza a API oficial **SQLite Online Backup** (`rusqlite::backup::Backup`) para capturar snapshots consistentes sem copiar arquivos WAL abertos diretamente. No Android, `android:allowBackup="false"` em `AndroidManifest.xml` impede cópia crua do banco WAL pelo Android Auto Backup. Quando protegido por senha, o pacote `.cfbackup` usa **Argon2id v19** (`m=32768 KiB, t=3, p=1`, salt aleatório de 128 bits, chave zeroizada em memória) e **XChaCha20-Poly1305** (nonce aleatório de 192 bits com AAD amarrado ao manifesto), além de checksum **SHA-256** e validação de posições FEN antes de qualquer escrita. O caminho local da engine (`engine_path`), credenciais e tokens locais **nunca** são exportados nem sobrescritos. Nenhuma modificação local ocorre sem inspeção prévia e confirmação explícita do usuário; o modo `restore` grava um snapshot de segurança `.pre-restore.bak` antes da transação atômica e limpa `games_fts` para impedir órfãos.

> **SBOM e conformidade de licenças (`1.0.0-rc.1`):** [sbom/chessforge-sbom.cdx.json](sbom/chessforge-sbom.cdx.json) (659 componentes, `0` vulnerabilidades em `npm audit`/`cargo audit`, `0` dependências GPL/AGPL de runtime). Relatório completo em [RELEASE_AUDIT_1.0.0-rc.1.md](RELEASE_AUDIT_1.0.0-rc.1.md).

A análise foi projetada para estudo e partidas concluídas. Futuras integrações que exijam autenticação deverão usar armazenamento de segredos do sistema operacional e os fluxos oficiais dos serviços.

A sincronização é iniciada manualmente e envia o nome de usuário público (normalizado e validado contra caracteres de caminho/URL) ao serviço selecionado. As requisições usam HTTPS, domínios oficiais fixos, sem redirecionamentos automáticos e com validação de certificado do sistema. A lista de arquivos mensais passa por validação de origem, conta e mês. O cliente mantém as requisições em série e persiste o prazo de retentativa de HTTP 429. Nomes, PGNs e metadados são guardados no catálogo local.


## Política de estudo, preparação prévia e jogo limpo

Os módulos de análise, comparação multi-engine, sparring com força ajustável, tablebases Syzygy locais, preparação para torneios, preparação contra adversários e relatórios exportáveis destinam-se **exclusivamente ao estudo offline, revisão pós-partida e preparação prévia**. O ChessForge não monitora janelas de navegadores ou clientes externos, não captura tabuleiros de partidas em andamento e não oferece sugestões em tempo real durante jogos competitivos. As partidas públicas de adversários são importadas com `ownership = 'opponent'` e mantidas isoladas das estatísticas pessoais (`ownership = 'personal'`). Os caminhos locais de múltiplas engines (`configured_engines`) e de tablebases Syzygy (`syzygy_settings`) permanecem restritos ao dispositivo local.
