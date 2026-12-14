# Conta YouTube (OAuth) — configuração de desenvolvimento

O login é opcional. O app continua funcionando sem conta.

## 1) Criar credencial OAuth (Google Cloud)
1. Crie/selecione um projeto no Google Cloud Console.
2. Habilite a **YouTube Data API v3**.
3. Configure a **OAuth consent screen**.
   - Em modo *Testing*, adicione seu e-mail em **Test users**.
4. Crie uma credencial **OAuth client ID** do tipo **Desktop app**.
5. Copie o Client ID (e o client secret, se quiser; app desktop é cliente público).

## 2) Credenciais (não versionar)

Escolha **ambiente** ou **arquivo**. A variável de ambiente vence o arquivo.

Ambiente:
```bash
export RUSTTUBE_GOOGLE_CLIENT_ID="SEU_CLIENT_ID.apps.googleusercontent.com"
# opcional:
export RUSTTUBE_GOOGLE_CLIENT_SECRET="SEU_CLIENT_SECRET"
```

Ou `~/.config/rusttube/config.json` (permissão `600`):
```json
{
  "youtube_api_key": "SUA_CHAVE_DA_API",
  "google_client_id": "SEU_CLIENT_ID.apps.googleusercontent.com",
  "google_client_secret": "SEU_CLIENT_SECRET"
}
```

O client secret de um cliente Desktop não é um segredo real, mas mantenha o
arquivo restrito ao seu usuário.

## 3) Teste
```bash
cargo run -- conta entrar
cargo run -- conta status
cargo run -- conta inscricoes
cargo run -- conta sair
```

## Segurança
- Tokens ficam no **keyring** do sistema (Secret Service). Sem fallback em texto puro.
- Não coloque client secret/tokens em `config.json`, no repo ou em logs.
- O logout remove a sessão local; para revogar acesso no Google, use as permissões da conta Google.

## Escopos
- Leitura: `https://www.googleapis.com/auth/youtube.readonly`
- Gerenciamento (inscrição/avaliação/comentário): `https://www.googleapis.com/auth/youtube.force-ssl`
