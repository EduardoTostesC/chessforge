# Guia do Usuário — ChessForge (`USER_GUIDE.md`)

Bem-vindo ao **ChessForge** (`1.0.0-rc.2`), sua plataforma completa e offline de estudo, análise e preparação competitiva de xadrez em português brasileiro para **Windows** e **Android**.

> **Tudo incluído na instalação:** você **não precisa baixar nem instalar nada por fora**. O motor **Stockfish 19**, o banco de dados SQLite, os cursos das 4 Academias, as 3.865 linhas ECO de aberturas, a Biblioteca dos 12 Grandes Mestres e os 13 Livros Interativos já vêm incluídos no aplicativo tanto no Windows quanto no Android.

---

## 1. Como Instalar no Windows

1. Baixe o instalador na página de **Releases do GitHub**:
   - **Instalador recomendado:** `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe`
   - **Alternativa portátil (sem instalação):** `ChessForge-v1.0.0-rc.2-windows-x64-portable.zip` (basta extrair a pasta inteira mantendo `ChessForge.exe` junto da subpasta `stockfish/` e abrir `ChessForge.exe`).
2. Ao executar o instalador `.exe`, se o Windows SmartScreen exibir um aviso por ser uma versão de testes sem assinatura comercial paga, clique em **Mais informações → Executar assim mesmo**.
3. Conclua o assistente e clique em **Iniciar ChessForge**.
4. **Pronto!** O Stockfish 19 embutido já é detectado automaticamente no primeiro clique.

> *Requisito Windows:* Windows 10 ou Windows 11 (64 bits) com WebView2 (já presente nativamente no Windows 10/11 atualizado).

---

## 2. Como Instalar no Android

1. No celular Android (`arm64-v8a`, padrão de praticamente todos os aparelhos modernos com Android 7.0+), baixe o arquivo:
   - `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk`
2. Toque no arquivo baixado no gerenciador de arquivos do celular.
3. Se o Android solicitar permissão, habilite **Instalar apps desconhecidos** para o navegador ou gerenciador de arquivos utilizado.
4. Conclua a instalação e abra o **ChessForge**.
5. **Pronto!** O Stockfish 19 nativo (`libstockfish.so`) já está embutido dentro do próprio APK e pronto para análise offline sem downloads extras.

---

## 3. Primeiro Acesso: Perfil e Contas Chess.com / Lichess (Opcional)

Você pode usar todas as academias, livros e análise imediatamente **sem criar conta nenhuma**. Quando quiser importar suas partidas online:

1. Abra a aba **Integrações**.
2. Cadastre seu **Perfil local** (ex.: seu nome).
3. Adicione uma ou mais contas públicas do **Chess.com** e/ou **Lichess** informando apenas seu nome de usuário público (não é necessário informar senha).
4. Escolha se deseja sincronizar todo o histórico ou apenas partidas novas (**Sincronização incremental**), e clique em **Sincronizar**.
5. O ChessForge importa suas partidas públicas concluídas (Bullet, Blitz, Rápidas, Pensadas, Diárias/Correspondência), elimina duplicatas e organiza tudo no seu banco offline.

---

## 4. Como Usar o Stockfish 19 e Analisar Partidas

- **Análise livre:** abra a aba **Análise**, mova peças no tabuleiro (clique ou arraste), cole um PGN/FEN pelo botão **PGN / FEN** e clique em **Analisar**. A barra de avaliação, as melhores variantes (MultiPV) e o WDL aparecem em tempo real.
- **Revisão de partidas completas:** abra a aba **Banco de partidas** ou **Revisões**, selecione uma partida importada e inicie a revisão lance a lance com gráfico de avaliação, momentos críticos e classificação de lances (`cf-eval-v1`).
- **Ajustes de CPU/Memória:** em **Configurações → Stockfish 19**, você pode ajustar threads e memória Hash (no Android os limites protegem bateria e temperatura). No Windows, usuários avançados também podem escolher outra engine UCI e voltar ao Stockfish 19 embutido quando quiserem.

---

## 5. Como Aproveitar Cada Módulo

| Aba | Para que serve no dia a dia |
| --- | --- |
| **Visão geral** | Resumo do seu perfil, ratings por modalidade, precisão média, revisões FSRS-5 pendentes, livros prontos, campeonatos e partidas recentes. |
| **Táticas** | 31 trilhas do Básico ao Competitivo, ciclos intensivos de repetição, cálculo sem mover peças, defesa tática e exercícios extraídos dos seus próprios erros. |
| **Aberturas** | 37 famílias ECO, explicações de planos e armadilhas, explorador de transposições, repertório pessoal por modalidade e revisão espaçada FSRS-5. |
| **Meio-jogo** | 28 conceitos estratégicos, Laboratório de Cálculo (9 categorias) e 28 partidas modelo no modo *Adivinhe o Lance*. |
| **Finais** | 40 módulos (mates, peões, Lucena, Philidor, Vancura, fortalezas, Saavedra/Réti), prática contra o Stockfish e consulta ao Oráculo / Syzygy. |
| **Livros** | **13 livros interativos prontos** (incluindo *Caderno Tático I* e *Caderno Tático II* originais), 4 modos de estudo, anotações pessoais e leitura acompanhada de PDFs privados locais. |
| **Biblioteca** | Partidas históricas verificadas de 12 Grandes Mestres, estudos clássicos, coleções, favoritos e conversor de notação EN/PT. |
| **Campeonatos** | Cadastro de torneios (Blitz, Rápidas e Pensadas), cronograma adaptativo, registro de rodadas, preparação contra adversários públicos e revisão pós-torneio. |
| **Banco de partidas** | Catálogo SQLite offline com busca por texto completo (FTS5), estrutura de peões, posição no tabuleiro e exportação PGN. |
| **Treinador pessoal** | Diagnóstico dos seus 19 padrões reais de erro (*Player Intelligence*) e plano diário/semanal recomendando atividades concretas do app. |
| **Revisões** | Fila de análise de partidas e fila unificada de revisão espaçada FSRS-5. |

---

## 6. Como Fazer Backup e Transportar Progresso (Windows ↔ Android)

O ChessForge é **100% local-first** (não envia seus dados para nuvem automaticamente). Para levar todo o seu progresso entre o computador e o celular:

1. Abra **Configurações → Backup portátil criptografado (`cf-backup-v1`)**.
2. Defina uma senha segura e clique em **Exportar backup** — será gerado um arquivo `.cfbackup` criptografado com Argon2id + XChaCha20-Poly1305.
3. Transfira o arquivo `.cfbackup` para o outro dispositivo (cabo USB, pen drive, nuvem pessoal ou mensageiro).
4. No outro dispositivo, abra **Configurações → Backup portátil**, selecione o arquivo `.cfbackup`, informe a senha e clique em **Restaurar**.
5. Partidas, análises, repertórios, progresso dos cursos, livros, revisões, anotações e planos de campeonato são restaurados sem duplicação e sem quebrar o caminho local do Stockfish.

---

## 7. Como Reportar Erros ou Sugerir Melhorias

1. Abra **Configurações → Diagnóstico técnico e licenças** e clique em **Exportar diagnóstico técnico (JSON)**. Esse arquivo contém apenas versão, sistema, tamanho do banco e contadores — **nenhuma partida pessoal, senha ou PDF é incluída**.
2. Acesse [GitHub Issues do ChessForge](https://github.com/EduardoTostesC/chessforge/issues/new/choose), escolha o modelo adequado (Bug, Android, Windows, Conteúdo Enxadrístico ou Desempenho) e anexe o diagnóstico JSON.
