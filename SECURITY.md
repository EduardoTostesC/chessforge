# Segurança e privacidade

A versão atual funciona localmente e armazena os dados na pasta do aplicativo, com a proteção oferecida pela conta Windows. O banco SQLite usa armazenamento comum de arquivos. Esta etapa não armazena credenciais.

A janela usa uma política de conteúdo restrita e a capacidade nativa se limita ao diálogo de abertura necessário para selecionar a engine. O código inicia o executável selecionado com permissões do usuário, em processo separado, com entradas UCI validadas e limites de busca. Selecione um executável proveniente de uma fonte confiável.

A análise foi projetada para estudo e partidas concluídas. Futuras integrações que exijam autenticação deverão usar armazenamento de segredos do sistema operacional e os fluxos oficiais dos serviços.

A sincronização é iniciada manualmente e envia o nome de usuário público ao serviço selecionado. As requisições usam HTTPS, domínios oficiais fixos e validação de certificado do sistema. A lista de arquivos mensais passa por validação de origem, conta e mês. O cliente mantém as requisições em série e persiste o prazo de retentativa de HTTP 429. Nomes, PGNs e metadados são guardados no catálogo local.
