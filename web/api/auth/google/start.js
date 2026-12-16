import crypto from "node:crypto";

const GOOGLE_AUTH_ENDPOINT = "https://accounts.google.com/o/oauth2/v2/auth";
const SCOPES = [
  "https://www.googleapis.com/auth/drive.file",
  "https://www.googleapis.com/auth/drive.appdata",
  "https://www.googleapis.com/auth/userinfo.email",
].join(" ");

function sendText(res, status, message) {
  res.writeHead(status, { "Content-Type": "text/plain; charset=utf-8" });
  res.end(message);
}

function signState(payloadObj, secret) {
  const payloadB64 = Buffer.from(JSON.stringify(payloadObj)).toString("base64url");
  const sig = crypto
    .createHmac("sha256", secret)
    .update(payloadB64)
    .digest("base64url");
  return `${payloadB64}.${sig}`;
}

export default async function handler(req, res) {
  const clientId = (process.env.GOOGLE_CLIENT_ID || "").trim();
  const stateSecret = (
    process.env.STATE_SECRET ||
    process.env.GOOGLE_CLIENT_SECRET ||
    ""
  ).trim();

  if (!clientId || !stateSecret) {
    sendText(
      res,
      500,
      "Auth broker is missing GOOGLE_CLIENT_ID / GOOGLE_CLIENT_SECRET env vars."
    );
    return;
  }

  const url = new URL(req.url || "/", "https://localhost");
  const portStr = req.query?.port ?? url.searchParams.get("port");
  const port = Number(portStr);
  const nonce = String(req.query?.nonce ?? url.searchParams.get("nonce") ?? "");

  if (!Number.isInteger(port) || port < 1024 || port > 65535) {
    sendText(res, 400, "Invalid loopback port.");
    return;
  }
  if (!/^[A-Za-z0-9_-]{16,128}$/.test(nonce)) {
    sendText(res, 400, "Invalid nonce.");
    return;
  }

  const proto = req.headers["x-forwarded-proto"] || "https";
  const host = req.headers["x-forwarded-host"] || req.headers.host;
  const redirectUri = `${proto}://${host}/api/auth/google/callback`;

  const state = signState({ port, nonce, ts: Date.now() }, stateSecret);
  const params = new URLSearchParams({
    client_id: clientId,
    redirect_uri: redirectUri,
    response_type: "code",
    scope: SCOPES,
    access_type: "offline",
    prompt: "consent",
    state,
  });

  res.writeHead(302, { Location: `${GOOGLE_AUTH_ENDPOINT}?${params.toString()}` });
  res.end();
}
