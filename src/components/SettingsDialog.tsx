import { useEffect, useState, type FormEvent } from "react";
import type { ConnectionInfo, ReaderBackend } from "../lib/models";

function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function SettingsDialog({
  open,
  backend,
  onClose,
  onSaved,
}: {
  open: boolean;
  backend: ReaderBackend;
  onClose: () => void;
  onSaved: (info: ConnectionInfo) => void;
}) {
  const [baseUrl, setBaseUrl] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [allowInvalidCerts, setAllowInvalidCerts] = useState(false);
  const [busy, setBusy] = useState(false);
  const [loadingSettings, setLoadingSettings] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [connectionInfo, setConnectionInfo] = useState<ConnectionInfo | null>(null);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setError(null);
    setConnectionInfo(null);
    setLoadingSettings(true);
    void backend
      .getSettings()
      .then((settings) => {
        if (cancelled) return;
        setBaseUrl(settings.baseUrl);
        setApiKey(settings.apiKey);
        setAllowInvalidCerts(settings.allowInvalidCerts);
      })
      .catch((loadError: unknown) => {
        if (!cancelled) setError(errorMessage(loadError));
      })
      .finally(() => {
        if (!cancelled) setLoadingSettings(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open, backend]);

  if (!open) return null;

  const disabled = busy || loadingSettings;

  async function handleTestConnection() {
    setBusy(true);
    setError(null);
    setConnectionInfo(null);
    try {
      const info = await backend.testConnection({ baseUrl, apiKey, allowInvalidCerts });
      setConnectionInfo(info);
    } catch (testError) {
      setError(errorMessage(testError));
    } finally {
      setBusy(false);
    }
  }

  async function handleSave(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    setConnectionInfo(null);
    try {
      const info = await backend.saveSettings({ baseUrl, apiKey, allowInvalidCerts });
      setConnectionInfo(info);
      onSaved(info);
    } catch (saveError) {
      setError(errorMessage(saveError));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/40 p-4">
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Miniflux 设置"
        className="w-full max-w-md rounded-lg bg-white p-5 shadow-xl"
      >
        <h2 className="text-lg font-semibold">连接 Miniflux</h2>
        <p className="mt-1 text-sm text-slate-500">
          填写你的 Miniflux 服务器地址和 API Key。API Key 可在 Miniflux 的“设置 → API 密钥”中创建。
        </p>
        <form className="mt-4 space-y-4" onSubmit={(event) => void handleSave(event)}>
          <label className="block text-sm">
            <span className="mb-1 block font-medium">Miniflux 服务器地址</span>
            <input
              type="url"
              required
              disabled={disabled}
              value={baseUrl}
              onChange={(event) => setBaseUrl(event.target.value)}
              placeholder="https://miniflux.example.com"
              className="w-full rounded border border-slate-300 px-2 py-1.5 text-sm"
            />
          </label>
          <label className="block text-sm">
            <span className="mb-1 block font-medium">API Key</span>
            <input
              type="password"
              required
              disabled={disabled}
              value={apiKey}
              onChange={(event) => setApiKey(event.target.value)}
              placeholder="输入 Miniflux API Key"
              autoComplete="off"
              className="w-full rounded border border-slate-300 px-2 py-1.5 text-sm"
            />
          </label>
          <label className="flex items-start gap-2 text-sm text-slate-600">
            <input
              type="checkbox"
              disabled={disabled}
              checked={allowInvalidCerts}
              onChange={(event) => setAllowInvalidCerts(event.target.checked)}
              className="mt-1"
            />
            <span>
              忽略 TLS 证书校验（仅用于自签名/内网证书）
              <span className="mt-0.5 block text-xs text-slate-400">
                开启后会接受无效或自签名的 HTTPS 证书，请只在自己信任的服务器上使用。
              </span>
            </span>
          </label>
          {error ? (
            <div role="alert" className="rounded bg-red-50 px-3 py-2 text-sm text-red-700">
              {error}
            </div>
          ) : null}
          {connectionInfo ? (
            <div role="status" className="rounded bg-green-50 px-3 py-2 text-sm text-green-700">
              连接成功：{connectionInfo.username} · Miniflux {connectionInfo.version}
            </div>
          ) : null}
          <div className="flex justify-end gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={onClose}
              className="rounded border border-slate-300 px-3 py-1.5 text-sm hover:bg-slate-50 disabled:opacity-50"
            >
              取消
            </button>
            <button
              type="button"
              disabled={disabled}
              onClick={() => void handleTestConnection()}
              className="rounded border border-slate-300 px-3 py-1.5 text-sm hover:bg-slate-50 disabled:opacity-50"
            >
              测试连接
            </button>
            <button
              type="submit"
              disabled={disabled}
              className="rounded bg-slate-900 px-3 py-1.5 text-sm text-white hover:bg-slate-700 disabled:opacity-50"
            >
              保存
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
