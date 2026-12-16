import crypto from "node:crypto";

const GOOGLE_TOKEN_ENDPOINT = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_ENDPOINT = "https://www.googleapis.com/oauth2/v2/userinfo";
const MAX_STATE_AGE_MS = 10 * 60 * 1000;

function sendText(res, status, message) {
  res.writeHead(status, { "Content-Type": "text/plain; charset=utf-8" });
  res.end(message);
}

function verifyState(stateToken, secret) {
  const parts = String(stateToken || "").split(".");
  if (parts.length !== 2) return null;
  const [payloadB64, sigB64] = parts;
  const expected = crypto
    .createHmac("sha256", secret)
    .update(payloadB64)
    .digest("base64url");
  const a = Buffer.from(sigB64);
  const b = Buffer.from(expected);
  if (a.length !== b.length || !crypto.timingSafeEqual(a, b)) return null;

  try {
    const parsed = JSON.parse(Buffer.from(payloadB64, "base64url").toString("utf8"));
    if (
      !Number.isInteger(parsed.port) ||
      parsed.port < 1024 ||
      parsed.port > 65535 ||
      typeof parsed.nonce !== "string" ||
      typeof parsed.ts !== "number" ||
      Date.now() - parsed.ts > MAX_STATE_AGE_MS
    ) {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

export default async function handler(req, res) {
  const clientId = (process.env.GOOGLE_CLIENT_ID || "").trim();
  const clientSecret = (process.env.GOOGLE_CLIENT_SECRET || "").trim();
  const stateSecret = (process.env.STATE_SECRET || clientSecret).trim();

  if (!clientId || !clientSecret || !stateSecret) {
    sendText(res, 500, "Auth broker is not configured.");
    return;
  }

  const url = new URL(req.url || "/", "https://localhost");
  const rawState = req.query?.state ?? url.searchParams.get("state");
  const rawError = req.query?.error ?? url.searchParams.get("error");
  const rawCode = req.query?.code ?? url.searchParams.get("code");

  const state = verifyState(rawState, stateSecret);
  if (!state) {
    sendText(
      res,
      400,
      "Invalid or expired authentication state. Please try again from StickyDock."
    );
    return;
  }

  const loopbackBase = `http://127.0.0.1:${state.port}/callback`;

  if (rawError) {
    const errParams = new URLSearchParams({
      nonce: state.nonce,
      error: String(rawError),
    });
    res.writeHead(302, { Location: `${loopbackBase}?${errParams.toString()}` });
    res.end();
    return;
  }

  const code = String(rawCode || "");
  if (!code) {
    const errParams = new URLSearchParams({
      nonce: state.nonce,
      error: "missing_code",
    });
    res.writeHead(302, { Location: `${loopbackBase}?${errParams.toString()}` });
    res.end();
    return;
  }

  const proto = req.headers["x-forwarded-proto"] || "https";
  const host = req.headers["x-forwarded-host"] || req.headers.host;
  const redirectUri = `${proto}://${host}/api/auth/google/callback`;

  const tokenResp = await fetch(GOOGLE_TOKEN_ENDPOINT, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      code,
      client_id: clientId,
      client_secret: clientSecret,
      redirect_uri: redirectUri,
      grant_type: "authorization_code",
    }),
  });

  if (!tokenResp.ok) {
    const errText = await tokenResp.text();
    const errParams = new URLSearchParams({
      nonce: state.nonce,
      error: `token_exchange_failed: ${errText.slice(0, 180)}`,
    });
    res.writeHead(302, { Location: `${loopbackBase}?${errParams.toString()}` });
    res.end();
    return;
  }

  const tokens = await tokenResp.json();
  let email = "";
  try {
    const infoResp = await fetch(GOOGLE_USERINFO_ENDPOINT, {
      headers: { Authorization: `Bearer ${tokens.access_token}` },
    });
    if (infoResp.ok) {
      const info = await infoResp.json();
      email = info.email || "";
    }
  } catch {
    // non-fatal
  }

  const okParams = new URLSearchParams({
    nonce: state.nonce,
    access_token: tokens.access_token || "",
    refresh_token: tokens.refresh_token || "",
    expires_in: String(tokens.expires_in || 3600),
    email,
  });

  res.writeHead(302, { Location: `${loopbackBase}?${okParams.toString()}` });
  res.end();
}
