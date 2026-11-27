# ChessForge

Estação de treinamento de xadrez para Windows, em português brasileiro. Use a mesa local para jogar lances, importar posições FEN, percorrer partidas PGN e analisar posições com o Stockfish.

## Executar em desenvolvimento

Pré-requisitos e instruções completas em [BUILD_WINDOWS.md](BUILD_WINDOWS.md).

```powershell
npm ci
npm run tauri -- dev
```

Para experimentar o tabuleiro e os formatos no navegador, rode `npm run dev` e abra o endereço informado pelo Vite. SQLite e Stockfish estão disponíveis no aplicativo desktop.

## Usar a mesa de análise

1. Clique ou arraste as peças. Use os botões do histórico ou as setas ← e → com o foco fora do tabuleiro para percorrer a partida.
2. Abra **PGN / FEN** para colar ou importar uma única partida ou posição e exportar o que estiver aberto.
3. Em **Configurações**, selecione o executável Windows de uma versão oficial do Stockfish. A engine é instalada à parte. Volte à análise, selecione um perfil e clique em **Analisar posição**. [Releases do Stockfish](https://github.com/official-stockfish/Stockfish/releases)
4. Use **Salvar estudo** para gravar ou substituir a sessão local, incluindo posição no histórico e orientação do tabuleiro.

## Banco de partidas

Abra **Banco de partidas** e selecione um arquivo PGN em UTF-8 com uma ou várias partidas. Ao final, confira os totais de partidas importadas, duplicadas e rejeitadas. Uma importação interrompida conserva os lotes concluídos. Reimporte o arquivo para continuar aproveitando a deduplicação.

Use a busca por jogador ou evento e o filtro por resultado. **Abrir** leva a partida à posição inicial na mesa de análise. O catálogo conserva o PGN original, mesmo quando o tabuleiro aberto é alterado.

Consulte o [estado da implementação](IMPLEMENTATION_STATUS.md), o [roadmap](ROADMAP.md) e os [testes](TESTING.md).
