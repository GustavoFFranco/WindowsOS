# WindowsOS

**Um ambiente de trabalho modular inspirado no macOS, para o Windows 11.**

![Versão](https://img.shields.io/badge/vers%C3%A3o-0.5.18-orange)
![Plataforma](https://img.shields.io/badge/Windows-11%20x64-0078D4)
![Rust](https://img.shields.io/badge/Rust-native-CE422B)
![Licença](https://img.shields.io/badge/licen%C3%A7a-MIT-green)

WindowsOS é um projeto experimental de personalização e produtividade que amplia o ArcDockWin com uma interface integrada para organizar aplicativos, informação e rotinas de estudo. Não é um sistema operacional nem substitui o kernel do Windows.

> **Estado atual: 0.5.18 — versão de desenvolvimento.** Este repositório contém código-fonte e documentação, não instaladores ou executáveis. Uma compilação de teste sem assinatura gerou um alerta do Microsoft Defender; a investigação é pendente. Não desative a proteção nem execute pacotes anteriores para contornar o alerta.

## Funcionalidades

| Área | Recursos |
| --- | --- |
| Dock | Aplicativos fixados, organização, prévias, animações e atalhos |
| Barra superior | Módulos de sistema, bateria, rede, desempenho e calendário |
| Ilha dinâmica | Controles de mídia, avisos, estado de conexão e temporizador de foco |
| Widgets | Galeria com 26 tipos de cartões, tamanhos P/M/G, disposição e ajustes locais |
| Biblioteca | Catálogo de livros e materiais, estantes e rascunhos |
| Modo Foco | Perfis de estudo, objetivos, cronômetro e atalhos por perfil |
| Personalização | Temas, ícones, menus e configurações de layout |

## Arquitetura

- **Rust**, Win32, Direct2D/DirectWrite e tiny-skia: interface nativa, barra e widgets.
- **C# / Windows Forms e WebView2**: componente auxiliar Studio, Biblioteca, Modo Foco e Galeria.
- **HTML, CSS e JavaScript**: interfaces internas do Studio.
- **PowerShell e Python**: scripts de compilação, empacotamento e validação.

```text
src/        Núcleo Rust e módulos de interface
studio/     Componentes C# e interfaces WebView2
assets/     Recursos gráficos incorporados
locales/    Traduções
icons/      Scripts opcionais de personalização
packaging/  Ferramentas de empacotamento e testes
docs/       Guias, histórico de validação e referências
```

## Requisitos de desenvolvimento

Windows 11 x64, Rust/Cargo com toolchain MSVC, ferramentas C++/Windows SDK, PowerShell 7, .NET Framework e WebView2. O script do Studio obtém e verifica o hash do SDK WebView2. Para o MSI, o script requer Python 3.11/3.12 x64.

A compilação e os testes são destinados a um ambiente isolado de desenvolvimento. A publicação de binários e a automação de releases estão suspensas enquanto o alerta de segurança não for investigado. A versão não possui garantia de estabilidade ou compatibilidade com todos os dispositivos.

## Documentação

- [Guia dos recursos e ilha dinâmica](docs/ILHA.md) (histórico da 0.5.17)
- [Novidades e validação 0.5.18](docs/VALIDACAO-0.5.18.md)
- [Referências e créditos](docs/REFERENCIAS.md)
- [Referências da ilha](docs/REFERENCIAS-ILHA.md)
- [Histórico de validação e revisão](docs/)
- [Nota de segurança](SECURITY.md)

O relatório de 22/12/2026 registra 53 testes gerais e 13 verificações adicionais anteriores à publicação; esses resultados não substituem auditoria de segurança. O repositório foi preparado a partir da árvore de trabalho 0.5.18, sem dados pessoais de perfil nem artefatos compilados.

## Créditos

WindowsOS é desenvolvido por [Gustavo Ferreira Franco](https://github.com/GustavoFFranco) a partir de [ArcDockWin](https://github.com/claudsondouglas/ArcDockWin), de Claudson Douglas (MIT). As contribuições do projeto original e seus créditos estão preservados. O projeto é inspirado pelo macOS e não é afiliado à Apple ou à Microsoft.

Referências de interface incluem Boring Notch, NotchNook e Alcove. PowerToys é referência de organização de documentação para utilitários modulares; não implica reutilização do código. Consulte [referências detalhadas](docs/REFERENCIAS.md).

## Licença

[MIT](LICENSE), preservando copyright do projeto original. Recursos e dependências de terceiros mantêm suas respectivas licenças. O tema MacTahoe (GPL-3.0) é obtido separadamente pelos scripts opcionais e não é distribuído com este repositório.
