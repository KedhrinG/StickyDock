const GOOGLE_TOKEN_ENDPOINT = "https://oauth2.googleapis.com/token";

function sendJson(res, status, obj) {
  res.writeHead(status, { "Content-Type": "application/json; charset=utf-8" });
  res.end(JSON.stringify(obj));
}

async function readJsonBody(req) {
  if (req.body && typeof req.body === "object") {
    return req.body;
  }
  if (typeof req.body === "string") {
    try {
      return JSON.parse(req.body);
    } catch {
      return {};
    }
  }
  if (typeof req[Symbol.asyncIterator] !== "function") {
    return {};
  }
  const chunks = [];
  for await (const chunk of req) {
    chunks.push(typeof chunk === "string" ? Buffer.from(chunk) : chunk);
  }
  const raw = Buffer.concat(chunks).toString("utf8").trim();
  if (!raw) return {};
  try {
    return JSON.parse(raw);
  } catch {
    return {};
  }
}

export default async function handler(req, res) {
  if (req.method !== "POST") {
    sendJson(res, 405, { error: "Method not allowed" });
    return;
  }

  const clientId = (process.env.GOOGLE_CLIENT_ID || "").trim();
  const clientSecret = (process.env.GOOGLE_CLIENT_SECRET || "").trim();
  if (!clientId || !clientSecret) {
    sendJson(res, 500, { error: "Auth broker is not configured." });
    return;
  }

  const body = await readJsonBody(req);
  const refreshToken = String(body?.refresh_token || "").trim();
  if (!refreshToken) {
    sendJson(res, 400, { error: "Missing refresh_token" });
    return;
  }

  const tokenResp = await fetch(GOOGLE_TOKEN_ENDPOINT, {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      client_id: clientId,
      client_secret: clientSecret,
      refresh_token: refreshToken,
      grant_type: "refresh_token",
    }),
  });

  const data = await tokenResp.json().catch(() => ({}));
  if (!tokenResp.ok) {
    sendJson(res, tokenResp.status, data);
    return;
  }

  sendJson(res, 200, {
    access_token: data.access_token,
    expires_in: data.expires_in || 3600,
    refresh_token: data.refresh_token || null,
  });
}
