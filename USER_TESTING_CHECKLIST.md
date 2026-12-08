# Roteiro de Testes Reais do Proprietário — ChessForge (`USER_TESTING_CHECKLIST.md`)

**Versão de teste:** `1.0.0-rc.2`  
Use este checklist prático para validar a versão Windows e o APK Android em hardware real antes de promover a build para `1.0.0` estável.

---

## 1. Instalação e Primeiro Acesso — Windows x64

- [ ] Baixar `ChessForge-v1.0.0-rc.2-windows-x64-setup.exe` e verificar SHA-256 (opcional).
- [ ] Executar instalação limpa sem instalar nenhum software extra de xadrez.
- [ ] Abrir o aplicativo pelo atalho do Menu Iniciar / Área de Trabalho.
- [ ] Confirmar em **Configurações → Stockfish 19** que aparece **"Stockfish 19 embutido pronto para uso"**.
- [ ] Confirmar na aba **Análise** que clicar em **Analisar** exibe profundidade, avaliação e linhas MultiPV imediatamente.

## 2. Instalação e Primeiro Acesso — Android (`arm64-v8a`)

- [ ] Transferir/baixar `ChessForge-v1.0.0-rc.2-android-arm64-v8a-debug.apk` no smartphone Android físico.
- [ ] Instalar o APK sem baixar nada por fora.
- [ ] Abrir o app e confirmar adaptação de tela (barra inferior móvel, áreas seguras / notch, rolagem suave).
- [ ] Confirmar em **Configurações → Stockfish 19** que `libstockfish.so` foi detectada automaticamente.
- [ ] Abrir a aba **Análise**, mover peças por toque e por arraste, testar promoção de peão e inversão do tabuleiro.
- [ ] Clicar em **Analisar** e confirmar resposta real do Stockfish 19 no celular (sem travamento ou superaquecimento).
- [ ] Encerrar o app completamente, reabrir e confirmar que o estudo e o tema continuam salvos.
- [ ] Ativar **Modo Avião** e confirmar que todas as abas educacionais, livros e Stockfish continuam funcionando offline.

## 3. Integrações Chess.com e Lichess

- [ ] Cadastrar seu perfil em **Integrações** e adicionar sua conta Chess.com e/ou Lichess.
- [ ] Executar sincronização e confirmar importação de partidas (Blitz, Rápidas, Pensadas) com metadados preservados.
- [ ] Repetir a sincronização e confirmar que não houve duplicação de partidas.
- [ ] Abrir **Visão geral** e conferir se ratings, contagem de partidas e aberturas mais jogadas refletem seus dados reais.

## 4. Análise e Diagnóstico Pessoal

- [ ] Abrir uma partida sincronizada em **Revisões** e rodar análise completa com Stockfish 19.
- [ ] Verificar gráfico de avaliação, momentos críticos e exploração livre de variantes.
- [ ] Abrir **Treinador pessoal → Diagnóstico** e verificar padrões identificados com link direto às partidas reais.

## 5. Academias, Biblioteca, Livros e Campeonatos

- [ ] **Táticas:** resolver ao menos 2 exercícios em uma trilha e testar cálculo sem mover peças.
- [ ] **Aberturas:** explorar uma família ECO, consultar planos/armadilhas e adicionar uma linha ao repertório pessoal.
- [ ] **Meio-jogo:** abrir um conceito estratégico e testar 1 exercício no modo *Adivinhe o Lance*.
- [ ] **Finais:** abrir um final elementar (ex.: Lucena/Philidor) e praticar 2 lances contra o Stockfish 19.
- [ ] **Livros:** abrir a aba **Livros**, confirmar os **13 livros** (incluindo *Caderno Tático I* e *Caderno Tático II*), resolver 1 exercício em cada e verificar registro de progresso separado (leitura vs. domínio).
- [ ] **Biblioteca:** abrir uma partida histórica de Grande Mestre e testar busca/favoritos.
- [ ] **Campeonatos:** cadastrar 1 campeonato (Blitz, Rápidas ou Pensadas), revisar o cronograma gerado e registrar 1 rodada.

## 6. Backup Portátil (Windows ↔ Android) e Diagnóstico

- [ ] Exportar um backup `.cfbackup` com senha em um dispositivo.
- [ ] Restaurar esse mesmo arquivo `.cfbackup` no outro dispositivo e confirmar preservação de partidas, progresso e Stockfish local.
- [ ] Em **Configurações → Diagnóstico técnico e licenças**, testar **Exportar diagnóstico técnico (JSON)** e verificar que o arquivo gerado é legível e sem dados sensíveis.

## 7. Atualização e Desinstalação (Windows)

- [ ] Reexecutar o instalador por cima de uma instalação existente e confirmar preservação integral do banco SQLite do usuário.
- [ ] Testar desinstalação limpa quando desejado.
