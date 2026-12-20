# UltraMode

Modo **Ultra Desempenho** para Windows: um clique deixa o sistema enxuto, com só o essencial ativo, e outro clique restaura tudo. Interface escura feita em Rust (egui), com comparação **antes e depois**.

## O que faz ao ativar

- Plano de energia **Desempenho Máximo** (ou Alto Desempenho, se não houver)
- Desativa animações, transparência, Game DVR e apps em segundo plano; liga o Modo Jogo
- Para ~37 serviços não essenciais (SysMain, indexação de busca, telemetria, diagnóstico, Windows Update, Xbox, spooler de impressão, serviços por usuário etc.)
- Núcleos da CPU sempre ativos e sem economia de energia (apenas no plano criado, removido ao restaurar)
- Recupera RAM ociosa dos programas abertos (ganho parcialmente temporário)
- Encerra OneDrive, Teams, Widgets, Phone Link, Skype e Game Bar
- Limpa os arquivos temporários do usuário

Tudo é **reversível**: o estado original (plano de energia, valores do registro e serviços que estavam rodando) fica salvo em `C:\ProgramData\UltraDesempenho\estado.json` e é restaurado ao desativar ou ao fechar o programa.

## Antes e depois

Ao ativar, o programa mede RAM, CPU, processos e serviços ativos, aplica o modo e mede de novo. A aba **Antes e depois** mostra a comparação.

## Uso

Requer Windows 10/11 e permissão de administrador (o programa pede sozinho via UAC).

```powershell
cargo build --release
```

O executável fica em `target\release\ultra-desempenho.exe`. Se o caminho do projeto for longo, o linker pode falhar (LNK1104); use uma pasta de saída curta:

```powershell
$env:CARGO_TARGET_DIR="C:\ud"; cargo build --release
```

## Avisos

- Apps encerrados (OneDrive, Teams etc.) não reabrem sozinhos ao restaurar.
- Com o spooler parado não é possível imprimir; com o Windows Update parado nada é baixado. Edite a lista `$servicos` em `UltraDesempenho.ps1` se precisar.
- Serviços críticos (rede, áudio, vídeo, Defender, Explorer) não são tocados.
- Use por sua conta e risco.

## Licença

MIT

