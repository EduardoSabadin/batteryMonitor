# Gerando Executável - PS5 Battery Monitor

## Método Automático (Recomendado)

Execute o script de build:

```cmd
python build_exe.py
```

Isso irá:
1. Instalar PyInstaller automaticamente (se necessário)
2. Compilar o programa em um único arquivo `.exe`
3. Gerar o executável em: `dist\PS5BatteryMonitor.exe`

## Método Manual

Se preferir fazer manualmente:

### 1. Instalar PyInstaller

```cmd
pip install pyinstaller
```

### 2. Gerar o Executável

```cmd
pyinstaller --onefile --windowed --name=PS5BatteryMonitor --clean ps5_battery_monitor.py
```

Parâmetros:
- `--onefile`: Gera um único arquivo .exe (sem dependências)
- `--windowed`: Sem janela de console (apenas system tray)
- `--name`: Nome do executável final
- `--clean`: Limpa cache anterior

### 3. Executável Gerado

O arquivo será criado em: `dist\PS5BatteryMonitor.exe`

## Distribuição

### Arquivo Final

- **Tamanho**: ~30-50 MB (inclui Python + PyQt5 + hidapi)
- **Compatibilidade**: Windows 7/8/10/11 (64-bit)
- **Dependências**: Nenhuma! Tudo está embutido no .exe

### Como Compartilhar

Basta copiar o arquivo `PS5BatteryMonitor.exe` para qualquer PC Windows.

**Nenhuma instalação necessária!** O destinatário só precisa:
1. Ter um controle PS5 conectado (Bluetooth ou USB)
2. Clicar duas vezes no .exe

### Nota sobre Antivírus

O Windows Defender pode inicialmente bloquear o executável (falso positivo comum com PyInstaller).

**Solução**:
1. Clique em "Mais informações"
2. Clique em "Executar assim mesmo"

Ou adicione exceção no Windows Defender.

## Reduzindo o Tamanho (Opcional)

Se quiser um executável menor (~15-20 MB), use UPX:

### 1. Baixar UPX

Baixe de: https://github.com/upx/upx/releases

Extraia para uma pasta (ex: `C:\upx`)

### 2. Build com UPX

```cmd
pyinstaller --onefile --windowed --name=PS5BatteryMonitor --upx-dir=C:\upx --clean ps5_battery_monitor.py
```

Isso comprime o executável em até 50%!

## Criando um Ícone Personalizado (Opcional)

### 1. Criar/Obter um arquivo .ico

Você pode:
- Criar em: https://www.favicon-generator.org/
- Converter PNG para ICO online
- Usar um ícone de controle PS5

### 2. Build com Ícone

```cmd
pyinstaller --onefile --windowed --name=PS5BatteryMonitor --icon=icon.ico --clean ps5_battery_monitor.py
```

## Troubleshooting

### "PyInstaller não reconhecido"

```cmd
python -m PyInstaller --onefile --windowed --name=PS5BatteryMonitor ps5_battery_monitor.py
```

### Executável não abre

Execute via CMD para ver erros:
```cmd
dist\PS5BatteryMonitor.exe
```

### Falta de DLL

O PyInstaller deve incluir tudo automaticamente. Se houver erro:
```cmd
pyinstaller --onefile --windowed --name=PS5BatteryMonitor --hidden-import=hid --clean ps5_battery_monitor.py
```

## Estrutura de Arquivos Final

```
Nova pasta/
├── ps5_battery_monitor.py    (código fonte)
├── build_exe.py               (script de build)
├── requirements.txt           (dependências)
├── README.md                  (documentação)
├── build/                     (pasta temporária - pode deletar)
└── dist/
    └── PS5BatteryMonitor.exe  (← ARQUIVO FINAL PARA DISTRIBUIR)
```

## Testando o Executável

1. Feche qualquer instância rodando do Python
2. Execute: `dist\PS5BatteryMonitor.exe`
3. Verifique o ícone na bandeja do sistema
4. Conecte um controle PS5
5. Veja o overlay no canto superior direito

## Para Distribuição Profissional

Se quiser criar um instalador completo:

### NSIS (Nullsoft Scriptable Install System)

1. Baixe NSIS: https://nsis.sourceforge.io/
2. Crie um script de instalador
3. Gera um `PS5BatteryMonitor_Setup.exe`

Ou use ferramentas como:
- **Inno Setup**: https://jrsoftware.org/isinfo.php
- **Advanced Installer**: https://www.advancedinstaller.com/

Isso permite:
- Instalação no menu Iniciar
- Desinstalador
- Atalhos automáticos
- Aparência mais profissional
