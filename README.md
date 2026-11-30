# ChessForge

Estação local de treinamento e análise de xadrez para Windows, em português brasileiro. Use a mesa local para jogar lances, explorar variantes sem perder o PGN original, importar posições FEN, gerenciar seu banco local de partidas e analisar posições com o Stockfish.

## Executar em desenvolvimento

Pré-requisitos e instruções completas em [BUILD_WINDOWS.md](BUILD_WINDOWS.md).

```powershell
npm ci
npm run tauri -- dev
```

Para experimentar o tabuleiro e os formatos no navegador, rode `npm run dev` e abra o endereço informado pelo Vite. SQLite, catálogo local, sincronização e Stockfish estão disponíveis no aplicativo desktop.

## Usar a mesa de análise

1. Clique ou arraste as peças em peças Staunton vetoriais. Acompanhe jogadores, ratings, peças capturadas e saldo material nas faixas superior e inferior.
2. Navegue pelo histórico com rolagem automática usando os botões ou atalhos de teclado: `←` e `→` avançam/retrocedem, `Home`/`↑` e `End`/`↓` vão ao início/fim e `F` inverte o tabuleiro. Use o botão direito do mouse para marcar casas e desenhar setas de cálculo.
3. Jogar um lance alternativo no meio de qualquer partida (ou clicar em uma variante da engine) abre automaticamente uma **Linha de exploração** não destrutiva; clique em **Voltar à linha principal** para retomar a partida original intacta.
4. Abra **PGN / FEN** para colar, abrir arquivo, copiar ou exportar a partida (com nome sugerido pelos jogadores) ou posição atual.
5. Em **Configurações**, selecione o executável Windows de uma versão oficial do Stockfish. A engine é instalada à parte. Volte à análise, selecione um perfil (ou habilite **Analisar automaticamente ao navegar**) e acompanhe a barra de avaliação vertical, seta do melhor lance, barra WDL e linhas MultiPV clicáveis. [Releases do Stockfish](https://github.com/official-stockfish/Stockfish/releases)
6. Use **Salvar estudo** para gravar ou substituir a sessão local (linha principal, cursor e orientação do tabuleiro).

## Visão geral e Banco de partidas

A **Visão geral** reúne o resumo da sessão aberta, os totais offline do banco por origem (PGN local, Chess.com e Lichess), o status do Stockfish e as cinco partidas mais recentes para abertura em um clique.

Em **Banco de partidas**, selecione um arquivo PGN em UTF-8 com uma ou várias partidas. Ao final, confira os totais de importadas, duplicadas e rejeitadas. Uma importação interrompida conserva os lotes concluídos.

Use a busca multi-termo sem distinção de acentos (por jogador, evento ou código ECO), além dos filtros por **Origem** e **Resultado**. A tabela exibe ratings, ECO, ritmo/modalidade, resultado e lances. **Abrir** leva a partida à mesa de análise preservando o PGN original; a exclusão exige confirmação em dois passos.

## Sincronizar partidas públicas

Em **Integrações**, escolha Chess.com ou Lichess, informe o nome de usuário e clique em **Sincronizar partidas**. O ChessForge baixa partidas públicas concluídas de xadrez clássico e pré-filtra registros já conhecidos antes de acionar a validação. Os lotes gravados permanecem disponíveis offline no **Banco de partidas**.

As próximas sincronizações reaproveitam os dados anteriores. Use **Revisar histórico completo** para buscar novamente todos os arquivos, por exemplo, partidas por correspondência do Lichess iniciadas antes da janela incremental de sete dias. A deduplicação continua ativa. As APIs públicas usadas dispensam senha e token.

Consulte o [estado da implementação](IMPLEMENTATION_STATUS.md), o [roadmap](ROADMAP.md) e os [testes](TESTING.md).
