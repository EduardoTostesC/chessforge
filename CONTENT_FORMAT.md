# Formato de Pacotes Educacionais (`cf-edu-pack-v1`)

O ChessForge separa **conteúdo curricular** de **progresso do usuário** por meio de pacotes JSON versionados e auditáveis (`cf-edu-pack-v1`), garantindo expansão incremental de cursos e controle de espaço em disco no Windows e no Android.

---

## 1. Estrutura do Pacote (`EduPackage`)

```json
{
  "manifest": {
    "schemaVersion": "cf-edu-pack-v1",
    "packageId": "cf-custom-tactics-01",
    "version": "1.0.0",
    "title": "Tática Aplicada: Estruturas de Ataque",
    "description": "Curso complementar verificado com diagramas e provas inéditas.",
    "domain": "tactics",
    "author": "Equipe Pedagógica ChessForge",
    "license": "CC-BY-SA-4.0",
    "origin": "custom_import",
    "language": "pt-BR",
    "level": "intermediate",
    "objectives": [
      "Calcular sacrifícios temáticos no ponto h7 com verificação de recursos defensivos."
    ],
    "dependencies": ["cf-core-tactics"],
    "reviewStatus": "verified",
    "isOptional": true,
    "contentSha256": "<sha256-hex-64-chars-ou-vazio-para-calculo-no-import>"
  },
  "courses": [
    {
      "courseId": "custom-tactics-inter-01",
      "domain": "tactics",
      "level": "intermediate",
      "title": "...",
      "summary": "...",
      "objectives": ["..."],
      "prerequisites": ["tactics-basic"],
      "references": [
        { "title": "...", "author": "...", "year": "2026", "note": "..." }
      ],
      "modules": [
        {
          "moduleId": "m1",
          "title": "...",
          "description": "...",
          "chapters": [
            {
              "chapterId": "c1",
              "title": "...",
              "summary": "...",
              "lessons": [
                {
                  "lessonId": "custom-lesson-01",
                  "title": "...",
                  "objectives": ["..."],
                  "prerequisites": [],
                  "explanationMd": "## Título\n\nExplicação original com ao menos 80 caracteres...",
                  "diagrams": [
                    {
                      "title": "...",
                      "fen": "3q1k2/8/8/2N5/8/8/5PPP/6K1 w - - 0 1",
                      "caption": "...",
                      "arrows": ["c5e6"],
                      "highlights": ["e6", "f8", "d8"]
                    }
                  ],
                  "examples": [
                    {
                      "title": "...",
                      "pgn": "1. e4 e5 2. Nf3 Nc6 *",
                      "commentary": "...",
                      "sourceNote": "Exemplo pedagógico autoral."
                    }
                  ],
                  "variantTree": [
                    {
                      "label": "Linha principal",
                      "fen": "3q1k2/8/8/2N5/8/8/5PPP/6K1 w - - 0 1",
                      "moveUci": "c5e6",
                      "moveSan": "Ne6+",
                      "note": "..."
                    }
                  ],
                  "activities": [
                    {
                      "activityId": "act-1",
                      "kind": "move_choice",
                      "title": "...",
                      "prompt": "...",
                      "fen": "3q1k2/8/8/2N5/8/8/5PPP/6K1 w - - 0 1",
                      "expectedMovesUci": ["c5e6"],
                      "equivalentFirstMovesUci": [],
                      "options": [],
                      "correctOptionId": null,
                      "isUnseen": false,
                      "allowHint": true,
                      "hint": "...",
                      "explanation": "...",
                      "engineEloTarget": null
                    },
                    {
                      "activityId": "act-unseen",
                      "kind": "mastery_exam",
                      "title": "Prova de domínio (posição inédita)",
                      "prompt": "...",
                      "fen": "4k3/4q3/8/8/8/8/5PPP/4R1K1 w - - 0 1",
                      "expectedMovesUci": ["e1e7"],
                      "equivalentFirstMovesUci": [],
                      "options": [],
                      "correctOptionId": null,
                      "isUnseen": true,
                      "allowHint": false,
                      "hint": "",
                      "explanation": "...",
                      "engineEloTarget": null
                    }
                  ],
                  "references": [
                    { "title": "...", "author": "...", "year": "2026", "note": "..." }
                  ],
                  "estimatedMinutes": 15,
                  "reviewStatus": "verified"
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

---

## 2. Pipeline Automatizado de Validação (`validate_edu_package`)

Implementado em [src-tauri/src/education/validator.rs](src-tauri/src/education/validator.rs). Nenhum pacote é instalado ou atualizado no SQLite sem passar por **todas** as verificações abaixo:

1. **Schema e Versionamento**: `schemaVersion == "cf-edu-pack-v1"`, `packageId` estável não vazio, `version` SemVer válida (`X.Y.Z`), limite máximo seguro de 16 MiB por arquivo JSON.
2. **Procedência Editorial**: `author`, `license`, `origin` e `language` obrigatórios; `objectives` e `courses` não vazios.
3. **Integridade Criptográfica (SHA-256)**: calcula o hash canônico de `courses` (`compute_package_content_sha256`). Se `manifest.contentSha256` vier preenchido e divergir do hash calculado, o pacote é **rejeitado imediatamente** como corrompido ou adulterado.
4. **Qualidade Editorial por Lição**:
   - Mínimo de 1 objetivo pedagógico.
   - Explicação teórica substantiva (`>= 80` caracteres) — bloqueia lições vazias ou genéricas.
   - Mínimo de 1 atividade regular (`isUnseen == false`) **e** 1 prova de domínio em posição inédita (`isUnseen == true`).
   - Proibição de dicas em `mastery_exam` (`allowHint` deve ser `false`).
   - Explicação obrigatória em todas as atividades e ao menos 1 referência bibliográfica/procedência.
5. **Validação de Regras de Xadrez (`cozy-chess`)**:
   - **Todos os diagramas**: FEN validada integralmente.
   - **Todas as árvores de variantes**: FEN validada e lance UCI verificado como legal na posição.
   - **Todos os exemplos PGN**: sequência PGN validada.
   - **Todas as atividades**: FEN validada, cada lance de `expectedMovesUci` aplicado sequencialmente verificando legalidade estrita, e cada alternativa em `equivalentFirstMovesUci` validada como lance legal na posição inicial da atividade.

---

## 3. Ciclo de Vida sem Perda de Progresso (Windows e Android)

As tabelas `edu_lesson_progress` e `edu_activity_attempts` (Migração v12 em [src-tauri/migrations/012_educational_academy_platform.sql](src-tauri/migrations/012_educational_academy_platform.sql)) são **intencionalmente desacopladas de `ON DELETE CASCADE`** em relação a `edu_lessons`:

- **Instalar pacote opcional** (`install_builtin_optional_edu_package`): adiciona cursos sob demanda (ex.: `cf-opt-specialist-endgames` no Android).
- **Atualizar pacote** (`import_edu_package_json`): substitui apenas os registros editoriais do pacote dentro de uma transação SQLite `IMMEDIATE`, mantendo intactos progresso, FSRS-5, anotações pessoais e histórico completo de tentativas por `lesson_id`.
- **Desinstalar pacote** (`uninstall_edu_package`): remove cursos/lições do banco para liberar espaço em disco preservando 100% do progresso caso o pacote seja reinstalado no futuro.
- **Exportar modelo** (`export_edu_package_template_json`): exporta um pacote completo já com `contentSha256` calculado para facilitar autoria e revisão editorial.
