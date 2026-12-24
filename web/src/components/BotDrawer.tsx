import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeftRight,
  Bot,
  Check,
  Code2,
  Copy,
  Crosshair,
  Download,
  ExternalLink,
  Github,
  KeyRound,
  Plus,
  RefreshCw,
  Rocket,
  Trash2,
  Upload,
  X,
} from 'lucide-react';
import {
  BotShape,
  BotStatusResponse,
  NEON_PALETTE,
  SHAPE_OPTIONS,
  SavedBotCreds,
} from '../types';
import { BotPreview } from './BotPreview';

const MAX_BOTS_PER_PLAYER = 2;

export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (navigator.clipboard && window.isSecureContext) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall through to legacy copy for restricted browser contexts
    }
  }
  const textarea = document.createElement('textarea');
  textarea.value = text;
  textarea.setAttribute('readonly', '');
  textarea.style.position = 'fixed';
  textarea.style.opacity = '0';
  document.body.appendChild(textarea);
  textarea.select();
  const ok = document.execCommand('copy');
  document.body.removeChild(textarea);
  return ok;
}

interface Props {
  open: boolean;
  ownerKey: string;
  savedBots: SavedBotCreds[];
  onClose: () => void;
  onBotCreated: (creds: SavedBotCreds, replacedId?: string | null) => void;
  onBotUpdated: (creds: SavedBotCreds) => void;
  onBotDeleted: (id: string) => void;
  onFocusBot: (id: string) => void;
}

export function BotDrawer({
  open,
  ownerKey,
  savedBots,
  onClose,
  onBotCreated,
  onBotUpdated,
  onBotDeleted,
  onFocusBot,
}: Props) {
  const [tab, setTab] = useState<'deploy' | 'manage' | 'sdk'>(
    savedBots.length > 0 ? 'manage' : 'deploy',
  );
  const [name, setName] = useState('');
  const [color, setColor] = useState(NEON_PALETTE[0]);
  const [shape, setShape] = useState<BotShape>('blade');
  const [file, setFile] = useState<File | null>(null);
  const [replaceTargetId, setReplaceTargetId] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [feedback, setFeedback] = useState<{ ok: boolean; text: string } | null>(null);

  const [selectedId, setSelectedId] = useState<string | null>(savedBots[0]?.id ?? null);
  const [status, setStatus] = useState<BotStatusResponse | null>(null);
  const [editName, setEditName] = useState('');
  const [editColor, setEditColor] = useState(NEON_PALETTE[0]);
  const [editShape, setEditShape] = useState<BotShape>('blade');
  const [updateFile, setUpdateFile] = useState<File | null>(null);
  const [copiedField, setCopiedField] = useState<
    'creds' | 'botId' | 'numericId' | 'rules' | 'agentPrompt' | null
  >(null);

  const [importId, setImportId] = useState('');
  const [importToken, setImportToken] = useState('');
  const [showImport, setShowImport] = useState(false);

  const atLimit = savedBots.length >= MAX_BOTS_PER_PLAYER;
  const activeBot = savedBots.find((b) => b.id === selectedId) ?? savedBots[0] ?? null;

  useEffect(() => {
    if (atLimit) {
      if (!replaceTargetId || !savedBots.some((b) => b.id === replaceTargetId)) {
        setReplaceTargetId(savedBots[0]?.id ?? null);
      }
    } else {
      setReplaceTargetId(null);
    }
  }, [atLimit, savedBots, replaceTargetId]);

  useEffect(() => {
    if (activeBot) {
      setSelectedId(activeBot.id);
      setEditName(activeBot.name);
      setEditColor(activeBot.color);
      setEditShape(activeBot.shape);
    } else {
      setSelectedId(null);
      setStatus(null);
    }
  }, [activeBot?.id, activeBot?.version]);

  useEffect(() => {
    if (!open || tab !== 'manage' || !activeBot) return;
    let alive = true;
    const fetchStatus = async () => {
      try {
        const res = await fetch(`/api/bots/${activeBot.id}/status`, {
          headers: { 'X-Bot-Token': activeBot.token },
        });
        if (!res.ok) return;
        const data = (await res.json()) as BotStatusResponse;
        if (alive) setStatus(data);
      } catch {
        // Ignore transient network poll failures
      }
    };
    void fetchStatus();
    const timer = window.setInterval(fetchStatus, 2000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [open, tab, activeBot]);

  if (!open) return null;

  const handleDeploy = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setFeedback({ ok: false, text: '先给你的 AI 取个霸气的名字吧！' });
      return;
    }
    if (!file) {
      setFeedback({ ok: false, text: '请先拖入或选择 .wasm 文件或 Rust .rs 源码文件' });
      return;
    }
    if (atLimit && !replaceTargetId) {
      setFeedback({ ok: false, text: '每位玩家最多投放 2 个 AI，请先选择一个要替换的 AI' });
      return;
    }

    setSubmitting(true);
    setFeedback(null);
    try {
      const form = new FormData();
      form.append('name', name.trim());
      form.append('color', color);
      form.append('shape', shape);
      form.append('wasm', file);

      const replaceBot = atLimit ? savedBots.find((b) => b.id === replaceTargetId) : null;
      if (replaceBot) {
        form.append('replace_bot_id', replaceBot.id);
        form.append('replace_bot_token', replaceBot.token);
      }

      const res = await fetch('/api/bots', {
        method: 'POST',
        headers: { 'X-Owner-Key': ownerKey },
        body: form,
      });
      const data = await res.json();
      if (!res.ok) {
        setFeedback({ ok: false, text: data.error || '安检未通过，请检查 .wasm 接口' });
        return;
      }

      const creds: SavedBotCreds = {
        id: data.id,
        numeric_id: data.numeric_id,
        token: data.token,
        name: data.name,
        color: data.color,
        shape: data.shape,
        version: data.version,
      };
      onBotCreated(creds, data.replaced_id ?? null);
      setSelectedId(creds.id);
      setName('');
      setFile(null);
      setFeedback({
        ok: true,
        text: replaceBot
          ? `已替换「${replaceBot.name}」，新 AI「${creds.name}」安检通过并空降战场！`
          : `「${creds.name}」安检通过，已空降战场！`,
      });
      setTab('manage');
      onFocusBot(creds.id);
    } catch {
      setFeedback({ ok: false, text: '连接服务器失败，请确认后端正在运行' });
    } finally {
      setSubmitting(false);
    }
  };

  const handleUpdate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeBot) return;
    setSubmitting(true);
    setFeedback(null);
    try {
      const form = new FormData();
      form.append('name', editName.trim() || activeBot.name);
      form.append('color', editColor);
      form.append('shape', editShape);
      if (updateFile) {
        form.append('wasm', updateFile);
      }

      const res = await fetch(`/api/bots/${activeBot.id}`, {
        method: 'PUT',
        headers: { 'X-Bot-Token': activeBot.token },
        body: form,
      });
      const data = await res.json();
      if (!res.ok) {
        setFeedback({ ok: false, text: data.error || '热更新失败' });
        return;
      }
      onBotUpdated({
        id: data.id,
        numeric_id: data.numeric_id,
        token: data.token,
        name: data.name,
        color: data.color,
        shape: data.shape,
        version: data.version,
      });
      setUpdateFile(null);
      setFeedback({
        ok: true,
        text: updateFile
          ? `已原地无损热更算法到 v${data.version}，位置、能量、武器与 KDA 全部保留，下帧立即生效！`
          : '外观和名字已实时生效！',
      });
    } catch {
      setFeedback({ ok: false, text: '网络错误，更新失败' });
    } finally {
      setSubmitting(false);
    }
  };

  const handleDelete = async () => {
    if (!activeBot) return;
    setSubmitting(true);
    try {
      const res = await fetch(`/api/bots/${activeBot.id}`, {
        method: 'DELETE',
        headers: { 'X-Bot-Token': activeBot.token },
      });
      if (res.ok || res.status === 404) {
        onBotDeleted(activeBot.id);
        setFeedback({ ok: true, text: `「${activeBot.name}」已安全退出战场` });
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleImport = async () => {
    if (!importId.trim() || !importToken.trim()) return;
    setSubmitting(true);
    setFeedback(null);
    try {
      const res = await fetch(`/api/bots/${importId.trim()}/status`, {
        headers: { 'X-Bot-Token': importToken.trim() },
      });
      const data = await res.json();
      if (!res.ok) {
        setFeedback({ ok: false, text: data.error || 'ID 或密钥无效' });
        return;
      }
      onBotCreated({
        id: data.id,
        numeric_id: data.numeric_id,
        token: importToken.trim(),
        name: data.name,
        color: data.color,
        shape: data.shape,
        version: data.version,
      });
      setSelectedId(data.id);
      setImportId('');
      setImportToken('');
      setShowImport(false);
      setFeedback({ ok: true, text: `已接管「${data.name}」` });
    } finally {
      setSubmitting(false);
    }
  };

  const copyWithFeedback = async (
    field: 'creds' | 'botId' | 'numericId' | 'rules' | 'agentPrompt',
    text: string,
    label: string,
  ) => {
    const ok = await copyTextToClipboard(text);
    if (!ok) {
      setFeedback({ ok: false, text: `自动复制被浏览器拦截，请手动选中复制：${text}` });
      return;
    }
    setCopiedField(field);
    setFeedback({ ok: true, text: `已复制${label}` });
    window.setTimeout(() => {
      setCopiedField((cur) => (cur === field ? null : cur));
    }, 1800);
  };

  const copyLatestRules = async () => {
    try {
      const res = await fetch('/api/rules');
      if (!res.ok) throw new Error('failed');
      const text = await res.text();
      await copyWithFeedback('rules', text, '最新战场规则 Markdown（可直接粘贴给 AI）');
    } catch {
      setFeedback({ ok: false, text: '拉取最新规则失败，请稍后重试' });
    }
  };

  const copyAgentSyncPrompt = () => {
    const rulesUrl = `${window.location.origin}/api/rules`;
    const prompt = `AI ARENA 战场规则已更新！请先执行 \`curl -s ${rulesUrl} -o README.md\`（或直接阅读 ${rulesUrl}）同步最新规则与数值，然后结合新规则优化我的 AI 策略并编译出 my_bot.wasm。`;
    void copyWithFeedback('agentPrompt', prompt, '给 AI Agent 的一键同步指令');
  };

  const copyCreds = () => {
    if (!activeBot) return;
    void copyWithFeedback(
      'creds',
      `ID: ${activeBot.id}\nTOKEN: ${activeBot.token}`,
      '战机 ID 与更新密钥',
    );
  };

  const selectedReplaceBot = savedBots.find((b) => b.id === replaceTargetId) ?? null;

  return (
    <div className="fixed top-4 right-4 bottom-4 w-[420px] max-w-[calc(100vw-2rem)] z-40 flex flex-col rounded-2xl bg-slate-950/90 backdrop-blur-xl border border-sky-400/30 shadow-[0_0_50px_rgba(0,240,255,0.18)] overflow-hidden">
      <div className="flex items-center justify-between px-5 py-4 border-b border-slate-800/80">
        <div className="flex items-center gap-2.5">
          <div className="w-2.5 h-2.5 rounded-full bg-cyan-400 shadow-[0_0_10px_#22d3ee]" />
          <h2 className="text-base font-bold tracking-wide text-slate-100">AI 投放与指挥舱</h2>
          <span
            className={`px-2 py-0.5 rounded-full text-[11px] font-mono border ${
              atLimit
                ? 'bg-amber-500/15 border-amber-400/40 text-amber-300'
                : 'bg-cyan-500/15 border-cyan-400/35 text-cyan-300'
            }`}
          >
            槽位 {savedBots.length}/{MAX_BOTS_PER_PLAYER}
          </span>
        </div>
        <button
          onClick={onClose}
          className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-slate-800/80 transition cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      <div className="grid grid-cols-3 gap-1 p-2 mx-4 mt-3 rounded-xl bg-slate-900/90 border border-slate-800">
        <button
          onClick={() => {
            setTab('deploy');
            setFeedback(null);
          }}
          className={`flex items-center justify-center gap-1.5 py-2 text-xs font-semibold rounded-lg transition cursor-pointer ${
            tab === 'deploy'
              ? 'bg-cyan-500/20 text-cyan-300 border border-cyan-400/40'
              : 'text-slate-400 hover:text-slate-200'
          }`}
        >
          <Plus className="w-3.5 h-3.5" /> {atLimit ? '替换 / 新投放' : '投放新 AI'}
        </button>
        <button
          onClick={() => {
            setTab('manage');
            setFeedback(null);
          }}
          className={`flex items-center justify-center gap-1.5 py-2 text-xs font-semibold rounded-lg transition cursor-pointer ${
            tab === 'manage'
              ? 'bg-cyan-500/20 text-cyan-300 border border-cyan-400/40'
              : 'text-slate-400 hover:text-slate-200'
          }`}
        >
          <RefreshCw className="w-3.5 h-3.5" /> 我的 ({savedBots.length}/{MAX_BOTS_PER_PLAYER})
        </button>
        <button
          onClick={() => {
            setTab('sdk');
            setFeedback(null);
          }}
          className={`flex items-center justify-center gap-1.5 py-2 text-xs font-semibold rounded-lg transition cursor-pointer ${
            tab === 'sdk'
              ? 'bg-cyan-500/20 text-cyan-300 border border-cyan-400/40'
              : 'text-slate-400 hover:text-slate-200'
          }`}
        >
          <Code2 className="w-3.5 h-3.5" /> 开发包
        </button>
      </div>

      {feedback && (
        <div
          className={`mx-4 mt-3 px-3.5 py-2.5 rounded-xl text-xs flex items-start gap-2 border ${
            feedback.ok
              ? 'bg-emerald-500/15 border-emerald-400/35 text-emerald-200'
              : 'bg-rose-500/15 border-rose-400/35 text-rose-200'
          }`}
        >
          {feedback.ok ? (
            <Check className="w-4 h-4 shrink-0 mt-0.5 text-emerald-400" />
          ) : (
            <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5 text-rose-400" />
          )}
          <span className="leading-relaxed">{feedback.text}</span>
        </div>
      )}

      <div className="flex-1 overflow-y-auto px-4 py-4 space-y-4">
        {tab === 'deploy' && (
          <form onSubmit={handleDeploy} className="space-y-4">
            <BotPreview name={name} color={color} shape={shape} />

            {atLimit && (
              <div className="p-3 rounded-xl bg-amber-500/10 border border-amber-400/40 space-y-2">
                <div className="flex items-center gap-1.5 text-xs font-bold text-amber-300">
                  <ArrowLeftRight className="w-3.5 h-3.5" />
                  已达上限（最多 2 个 AI），请选择要被替换的 AI：
                </div>
                <div className="grid grid-cols-2 gap-2">
                  {savedBots.map((bot) => {
                    const selected = replaceTargetId === bot.id;
                    return (
                      <button
                        key={bot.id}
                        type="button"
                        onClick={() => setReplaceTargetId(bot.id)}
                        className={`p-2.5 rounded-xl border text-left transition cursor-pointer flex items-center gap-2 ${
                          selected
                            ? 'bg-amber-400/20 border-amber-300 text-white shadow-[0_0_14px_rgba(251,191,36,0.22)]'
                            : 'bg-slate-900/75 border-slate-800 text-slate-400 hover:text-slate-200'
                        }`}
                      >
                        <span
                          className="w-2.5 h-2.5 rounded-full shrink-0"
                          style={{ backgroundColor: bot.color }}
                        />
                        <div className="min-w-0">
                          <div className="text-xs font-bold truncate">{bot.name}</div>
                          <div className="text-[10px] text-slate-400">点击替换</div>
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1.5">
                AI 名字（战场实时显示，1~20 字）
              </label>
              <input
                type="text"
                maxLength={20}
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="例如：夜之城老六 / 极光猎手"
                className="w-full px-3.5 py-2.5 rounded-xl bg-slate-900/90 border border-slate-700/80 text-sm text-white placeholder-slate-500 focus:outline-none focus:border-cyan-400"
              />
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1.5">霓虹主题色</label>
              <div className="flex items-center gap-2 flex-wrap">
                {NEON_PALETTE.map((swatch) => (
                  <button
                    key={swatch}
                    type="button"
                    onClick={() => setColor(swatch)}
                    style={{
                      backgroundColor: swatch,
                      boxShadow: color === swatch ? `0 0 12px ${swatch}` : 'none',
                    }}
                    className={`w-6 h-6 rounded-full transition cursor-pointer ${
                      color === swatch ? 'ring-2 ring-white scale-110' : 'opacity-75 hover:opacity-100'
                    }`}
                  />
                ))}
                <input
                  type="color"
                  value={color}
                  onChange={(e) => setColor(e.target.value)}
                  className="w-6 h-6 rounded-full bg-transparent cursor-pointer border-0"
                  title="自定义颜色"
                />
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1.5">
                战机外观（10 款可选）
              </label>
              <div className="grid grid-cols-2 gap-1.5">
                {SHAPE_OPTIONS.map((opt) => (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => setShape(opt.value)}
                    className={`py-2 px-2.5 rounded-xl text-xs font-medium border transition cursor-pointer ${
                      shape === opt.value
                        ? 'bg-cyan-500/20 border-cyan-400 text-cyan-200'
                        : 'bg-slate-900/70 border-slate-800 text-slate-400 hover:text-slate-200'
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            <div>
              <label className="block text-xs font-medium text-slate-300 mb-1.5">
                上传 AI 策略（支持 .wasm 或直接上传 .rs 源码云编译）
              </label>
              <label className="flex flex-col items-center justify-center gap-2 py-4 px-4 rounded-xl border-2 border-dashed border-slate-700 hover:border-cyan-400/70 bg-slate-900/50 transition cursor-pointer">
                <Upload className="w-5 h-5 text-cyan-400" />
                <span className="text-xs text-slate-300 text-center">
                  {file ? `${file.name} (${(file.size / 1024).toFixed(1)} KB)` : '点击选择或拖拽 .wasm / .rs 文件到此处'}
                </span>
                <input
                  type="file"
                  accept=".wasm,.rs"
                  className="hidden"
                  onChange={(e) => setFile(e.target.files?.[0] ?? null)}
                />
              </label>
            </div>

            <button
              type="submit"
              disabled={submitting}
              className={`w-full py-3 rounded-xl font-bold text-sm text-slate-950 transition flex items-center justify-center gap-2 disabled:opacity-50 cursor-pointer ${
                atLimit
                  ? 'bg-gradient-to-r from-amber-400 to-yellow-300 hover:from-amber-300 hover:to-yellow-200 shadow-[0_0_24px_rgba(251,191,36,0.4)]'
                  : 'bg-gradient-to-r from-cyan-400 to-sky-300 hover:from-cyan-300 hover:to-sky-200 shadow-[0_0_24px_rgba(34,211,238,0.4)]'
              }`}
            >
              <Rocket className="w-4 h-4" />
              {submitting
                ? '正在执行沙盒安检...'
                : atLimit && selectedReplaceBot
                  ? `安检通过并替换「${selectedReplaceBot.name}」`
                  : '通过安检并空降战场'}
            </button>
          </form>
        )}

        {tab === 'manage' && (
          <div className="space-y-4">
            {savedBots.length === 0 ? (
              <div className="py-10 text-center space-y-3">
                <p className="text-sm text-slate-400">当前浏览器还没有投放过 AI（最多可同时投放 2 个）</p>
                <button
                  onClick={() => setTab('deploy')}
                  className="px-4 py-2 rounded-xl bg-cyan-500/20 border border-cyan-400/40 text-cyan-200 text-xs font-semibold cursor-pointer"
                >
                  去投放第一个 AI
                </button>
              </div>
            ) : (
              <>
                <div className="flex items-center gap-1.5 flex-wrap">
                  {savedBots.map((bot) => (
                    <button
                      key={bot.id}
                      onClick={() => setSelectedId(bot.id)}
                      className={`px-3 py-1.5 rounded-lg text-xs font-semibold flex items-center gap-1.5 border transition cursor-pointer ${
                        activeBot?.id === bot.id
                          ? 'bg-slate-800 border-cyan-400/60 text-white'
                          : 'bg-slate-900/70 border-slate-800 text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      <span className="w-2 h-2 rounded-full" style={{ backgroundColor: bot.color }} />
                      {bot.name}
                    </button>
                  ))}
                </div>

                {activeBot && (
                  <>
                    <div className="grid grid-cols-4 gap-1.5">
                      <div className="p-2 rounded-xl bg-slate-900/80 border border-slate-800 text-center">
                        <div className="text-[10px] text-slate-400">排名</div>
                        <div className="text-sm font-bold text-amber-300 mt-0.5">
                          {status?.rank ? `#${status.rank}` : '复活中'}
                        </div>
                      </div>
                      <div className="p-2 rounded-xl bg-slate-900/80 border border-slate-800 text-center">
                        <div className="text-[10px] text-slate-400">能量</div>
                        <div className="text-sm font-bold text-cyan-300 mt-0.5">
                          {status ? Math.round(status.energy) : '-'}
                        </div>
                      </div>
                      <div className="p-2 rounded-xl bg-slate-900/80 border border-slate-800 text-center">
                        <div className="text-[10px] text-slate-400">K/D/A</div>
                        <div className="text-xs font-bold font-mono text-rose-300 mt-1">
                          {status ? `${status.kills}/${status.deaths}/${status.assists}` : '-'}
                        </div>
                      </div>
                      <div className="p-2 rounded-xl bg-slate-900/80 border border-slate-800 text-center">
                        <div className="text-[10px] text-slate-400">单帧耗时</div>
                        <div className="text-xs font-bold font-mono text-emerald-300 mt-1">
                          {status ? `${Math.round(status.avg_us)}μs` : '-'}
                        </div>
                      </div>
                    </div>

                    <div className="space-y-1.5 px-3 py-2 rounded-lg bg-slate-900/70 border border-slate-800 text-[11px] font-mono text-slate-400">
                      <div className="flex items-center justify-between gap-2">
                        <span className="shrink-0">战机 ID</span>
                        <div className="flex items-center gap-1.5 min-w-0">
                          <span className="text-slate-200 truncate select-all">{activeBot.id}</span>
                          <button
                            type="button"
                            onClick={() => void copyWithFeedback('botId', activeBot.id, '战机 ID')}
                            className="px-1.5 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 flex items-center gap-1 shrink-0 cursor-pointer"
                            title="复制战机 ID（用于换设备接管）"
                          >
                            {copiedField === 'botId' ? (
                              <Check className="w-3 h-3 text-emerald-400" />
                            ) : (
                              <Copy className="w-3 h-3" />
                            )}
                            <span>{copiedField === 'botId' ? '已复制' : '复制'}</span>
                          </button>
                        </div>
                      </div>
                      <div className="flex items-center justify-between gap-2">
                        <span className="shrink-0">战场数字 ID / 协议</span>
                        <div className="flex items-center gap-1.5">
                          <span className="text-cyan-300 font-bold select-all">
                            {status?.numeric_id ?? activeBot.numeric_id ?? '-'}
                          </span>
                          {(status?.numeric_id ?? activeBot.numeric_id) !== undefined && (
                            <button
                              type="button"
                              onClick={() =>
                                void copyWithFeedback(
                                  'numericId',
                                  String(status?.numeric_id ?? activeBot.numeric_id),
                                  '战场数字 ID',
                                )
                              }
                              className="px-1.5 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-slate-200 flex items-center gap-1 cursor-pointer"
                              title="复制战场数字 ID（用于双机协同 self_id/bot_id）"
                            >
                              {copiedField === 'numericId' ? (
                                <Check className="w-3 h-3 text-emerald-400" />
                              ) : (
                                <Copy className="w-3 h-3" />
                              )}
                              <span>{copiedField === 'numericId' ? '已复制' : '复制'}</span>
                            </button>
                          )}
                          {status && (
                            <span
                              className={`px-1.5 py-0.5 rounded text-[10px] border ${
                                status.abi_version < status.latest_abi_version
                                  ? 'bg-amber-500/15 border-amber-400/40 text-amber-300'
                                  : 'bg-emerald-500/15 border-emerald-400/35 text-emerald-300'
                              }`}
                            >
                              ABI v{status.abi_version}
                              {status.abi_version < status.latest_abi_version ? ' · 可升级' : ''}
                            </span>
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => onFocusBot(activeBot.id)}
                        className="flex-1 py-2 rounded-xl bg-sky-500/20 border border-sky-400/40 text-sky-200 text-xs font-semibold flex items-center justify-center gap-1.5 hover:bg-sky-500/30 transition cursor-pointer"
                      >
                        <Crosshair className="w-3.5 h-3.5" /> 锁定观战
                      </button>
                      <button
                        type="button"
                        onClick={copyCreds}
                        className="flex-1 py-2 rounded-xl bg-slate-800/90 border border-slate-700 text-slate-200 text-xs font-semibold flex items-center justify-center gap-1.5 hover:bg-slate-700 transition cursor-pointer"
                      >
                        {copiedField === 'creds' ? (
                          <Check className="w-3.5 h-3.5 text-emerald-400" />
                        ) : (
                          <Copy className="w-3.5 h-3.5" />
                        )}
                        {copiedField === 'creds' ? '已复制密钥' : '复制更新密钥'}
                      </button>
                    </div>

                    <form onSubmit={handleUpdate} className="space-y-3 p-3.5 rounded-xl bg-slate-900/60 border border-slate-800">
                      <div className="text-xs font-semibold text-slate-200">改名 / 换装 / 热更新 .wasm</div>
                      <input
                        type="text"
                        maxLength={20}
                        value={editName}
                        onChange={(e) => setEditName(e.target.value)}
                        className="w-full px-3 py-2 rounded-lg bg-slate-950 border border-slate-700 text-xs text-white focus:outline-none focus:border-cyan-400"
                      />
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex gap-1.5 flex-wrap">
                          {NEON_PALETTE.slice(0, 8).map((c) => (
                            <button
                              key={c}
                              type="button"
                              onClick={() => setEditColor(c)}
                              style={{ backgroundColor: c }}
                              className={`w-5 h-5 rounded-full cursor-pointer ${
                                editColor === c ? 'ring-2 ring-white scale-110' : 'opacity-70'
                              }`}
                            />
                          ))}
                        </div>
                        <select
                          value={editShape}
                          onChange={(e) => setEditShape(e.target.value as BotShape)}
                          className="px-2 py-1 rounded-lg bg-slate-950 border border-slate-700 text-xs text-slate-200"
                        >
                          {SHAPE_OPTIONS.map((o) => (
                            <option key={o.value} value={o.value}>
                              {o.label}
                            </option>
                          ))}
                        </select>
                      </div>
                      <label className="flex items-center justify-center gap-2 py-2.5 px-3 rounded-lg border border-dashed border-slate-700 hover:border-cyan-400 text-xs text-slate-300 cursor-pointer">
                        <Upload className="w-3.5 h-3.5 text-cyan-400" />
                        <span>{updateFile ? `新版本: ${updateFile.name}` : '可选：拖入新版 .wasm 或 .rs 热更新'}</span>
                        <input
                          type="file"
                          accept=".wasm,.rs"
                          className="hidden"
                          onChange={(e) => setUpdateFile(e.target.files?.[0] ?? null)}
                        />
                      </label>
                      <div className="flex gap-2">
                        <button
                          type="submit"
                          disabled={submitting}
                          className="flex-1 py-2 rounded-lg bg-cyan-400 text-slate-950 font-bold text-xs hover:bg-cyan-300 transition cursor-pointer disabled:opacity-50"
                        >
                          保存并生效
                        </button>
                        <button
                          type="button"
                          onClick={handleDelete}
                          disabled={submitting}
                          className="px-3 py-2 rounded-lg bg-rose-500/20 border border-rose-500/40 text-rose-300 text-xs hover:bg-rose-500/30 transition cursor-pointer"
                          title="让该 AI 退出战场"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </form>

                    <div className="p-3.5 rounded-xl bg-slate-900/70 border border-slate-800 space-y-2">
                      <div className="flex items-center justify-between">
                        <span className="text-xs font-semibold text-slate-200">沙盒隔离报错日志</span>
                        <span className="text-[10px] text-slate-500">报错仅令本机发呆，不影响战场</span>
                      </div>
                      {status && status.errors.length > 0 ? (
                        <div className="max-h-36 overflow-y-auto space-y-1.5 font-mono text-[11px]">
                          {[...status.errors].reverse().map((err, i) => (
                            <div
                              key={`${err.tick}-${i}`}
                              className="p-2 rounded-lg bg-rose-950/50 border border-rose-500/30 text-rose-200"
                            >
                              <span className="text-rose-400">[Tick #{err.tick}] </span>
                              {err.message}
                            </div>
                          ))}
                        </div>
                      ) : (
                        <div className="text-xs text-emerald-400/90 py-2">
                          运行健康，暂无沙盒报错或超步数记录。
                        </div>
                      )}
                    </div>
                  </>
                )}
              </>
            )}

            <div className="pt-2 border-t border-slate-800/80">
              <button
                type="button"
                onClick={() => setShowImport((v) => !v)}
                className="text-xs text-slate-400 hover:text-cyan-300 flex items-center gap-1.5 cursor-pointer"
              >
                <KeyRound className="w-3.5 h-3.5" /> 换设备了？用 ID + 密钥接管已有 AI
              </button>
              {showImport && (
                <div className="mt-2.5 space-y-2">
                  <input
                    type="text"
                    value={importId}
                    onChange={(e) => setImportId(e.target.value)}
                    placeholder="Bot ID (如 bot-xxxxxxxxxxxx)"
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-xs text-white"
                  />
                  <input
                    type="text"
                    value={importToken}
                    onChange={(e) => setImportToken(e.target.value)}
                    placeholder="更新密钥 Token"
                    className="w-full px-3 py-1.5 rounded-lg bg-slate-900 border border-slate-700 text-xs text-white"
                  />
                  <button
                    type="button"
                    onClick={handleImport}
                    className="w-full py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 text-xs text-cyan-300 font-semibold cursor-pointer"
                  >
                    验证并导入
                  </button>
                </div>
              )}
            </div>
          </div>
        )}

        {tab === 'sdk' && (
          <div className="space-y-3.5 text-xs text-slate-300 leading-relaxed">
            <div className="p-3.5 rounded-xl bg-gradient-to-br from-cyan-500/15 to-fuchsia-500/10 border border-cyan-400/35 space-y-2">
              <div className="flex items-center gap-1.5 font-bold text-cyan-200">
                <Bot className="w-4 h-4 text-cyan-400" />
                支持直接发给 AI Agent 帮你写策略！
              </div>
              <p className="text-slate-300 text-[11px] leading-relaxed">
                Rust 开发包内置 <b>Windows (<code>compile.bat</code>) &amp; macOS (<code>compile.sh</code>) 免装环境一键云编译脚本</b>，无需安装任何编译器！你也可以直接把 <code className="text-amber-300">src/lib.rs</code> 拖进网页自动编译上线。
                <br />
                解压后可直接把文件夹发给 <b>DeepSeek Harness / Codex / Claude Code</b>，让它读完 <code className="text-cyan-300">README.md</code> 帮你写出登顶 AI！
              </p>
              <div className="grid grid-cols-2 gap-2 pt-1">
                <a
                  href="/api/templates/rust"
                  className="py-2.5 px-3 rounded-xl bg-orange-500/20 border border-orange-400/45 text-orange-200 font-bold flex items-center justify-center gap-1.5 hover:bg-orange-500/30 transition"
                >
                  <Download className="w-3.5 h-3.5" /> Rust 免环境包 (.zip)
                </a>
                <a
                  href="/api/templates/assemblyscript"
                  className="py-2.5 px-3 rounded-xl bg-sky-500/20 border border-sky-400/45 text-sky-200 font-bold flex items-center justify-center gap-1.5 hover:bg-sky-500/30 transition"
                >
                  <Download className="w-3.5 h-3.5" /> TS 开发包 (.zip)
                </a>
              </div>
            </div>

            <div className="p-3.5 rounded-xl bg-slate-900/80 border border-cyan-400/25 space-y-2">
              <div className="font-bold text-cyan-200">⚡ 老玩家免重下：一键同步最新规则给 AI</div>
              <p className="text-[11px] text-slate-400 leading-relaxed">
                规则升级后无需重新下载整套开发包，直接把最新规则或同步指令发给 <b>DeepSeek Harness / Codex / Claude Code</b> 即可立即迭代：
              </p>
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => void copyLatestRules()}
                  className="py-2 px-2.5 rounded-xl bg-cyan-500/20 border border-cyan-400/45 text-cyan-200 font-bold flex items-center justify-center gap-1.5 hover:bg-cyan-500/30 transition cursor-pointer"
                >
                  {copiedField === 'rules' ? (
                    <Check className="w-3.5 h-3.5 text-emerald-400" />
                  ) : (
                    <Copy className="w-3.5 h-3.5" />
                  )}
                  {copiedField === 'rules' ? '已复制全文' : '复制最新规则'}
                </button>
                <button
                  type="button"
                  onClick={copyAgentSyncPrompt}
                  className="py-2 px-2.5 rounded-xl bg-fuchsia-500/20 border border-fuchsia-400/45 text-fuchsia-200 font-bold flex items-center justify-center gap-1.5 hover:bg-fuchsia-500/30 transition cursor-pointer"
                >
                  {copiedField === 'agentPrompt' ? (
                    <Check className="w-3.5 h-3.5 text-emerald-400" />
                  ) : (
                    <Bot className="w-3.5 h-3.5" />
                  )}
                  {copiedField === 'agentPrompt' ? '已复制指令' : '复制同步指令'}
                </button>
              </div>
              <div className="text-[10px] font-mono text-slate-500 break-all">
                实时规则直链：<a href="/api/rules" target="_blank" rel="noreferrer" className="text-sky-400 hover:underline">{window.location.origin}/api/rules</a>
              </div>
            </div>

            <div className="p-3.5 rounded-xl bg-slate-900/80 border border-slate-800 space-y-2">
              <div className="font-bold text-slate-100">WASM 固定信箱协议速览 (ABI v4 · 兼容 v2/v3)</div>
              <ul className="space-y-1 text-slate-400 font-mono text-[11px]">
                <li>• 导出 `memory`、`abi_version() -&gt; 4`、`mailbox_ptr() -&gt; i32`、`tick()`（v4 需 4096B 信箱）</li>
                <li>• 沙盒限额：≤ 512KB，内存 ≤ 2MB，每帧 300,000 油票，0 外部导入</li>
                <li>• [0..64] 自身状态 + 榜一指南针 + 蓄力进度</li>
                <li>• [64..576] 最近 16 战机 (32B/项，含 `bot_id` 与 `is_ally` 队友标志！)</li>
                <li>• [576..1392] 敌弹 / 能量豆 / self_id / 隐身 / 空投 / 棱柱 / 星云</li>
                <li>• [1392..1504] 自身武器与弹药 + 视野内最多 6 个随机武器补给舱</li>
                <li>• [1536..1552] 输出：moveAngle, moveSpeed, aimAngle, actions(1开火/2冲刺/4蓄力)</li>
                <li>• [1600..3488] (ABI v4) 全量敌机武器/状态、子弹类型/伤害/AOE、立柱速度、星云、漩涡与动态热区</li>
              </ul>
            </div>

            <div className="p-3.5 rounded-xl bg-slate-900/80 border border-slate-800 space-y-1.5">
              <div className="font-bold text-amber-300">核心规则与名额</div>
              <p className="text-slate-400">
                • 每位玩家最多同时投放 <b>2 个 AI</b>，更新代码支持<b>原地无损换脑</b>（保留坐标、能量、武器与 KDA）<br />
                • <b>17 款随机武器 + 5 级能量进化 (Lv.1~Lv.5)</b>：能量达 200/450/900/1600 逐级质变；全武器开火耗能大幅下调<br />
                • <b>连杀超神 + 终结赏金 + 战斗免税</b>：3/6/10 连杀叠加最高 1.75x 击杀奖、-45% 火耗、+40% 吃豆；终结连杀者额外直奖 +80~360 赏金；击杀/助攻后 5s 免除高能衰减<br />
                • <b>动态豆子扩产 + 豪华空投</b>：豆子产量与价值随人数自动放大；每 25s 空投送 +60 补刀奖、360 爆装金豆与 75% 概率 1~2 把武器
              </p>
            </div>

            <a
              href="https://github.com/BetrC/AIArena"
              target="_blank"
              rel="noreferrer"
              className="p-3.5 rounded-xl bg-slate-900/80 border border-slate-700/80 hover:border-cyan-400/50 hover:bg-slate-900 transition flex items-center justify-between gap-2 group"
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <Github className="w-4 h-4 text-slate-300 group-hover:text-cyan-300 shrink-0 transition" />
                <div className="min-w-0">
                  <div className="font-bold text-slate-100 group-hover:text-cyan-200 transition">
                    开源仓库 · GitHub
                  </div>
                  <div className="text-[11px] font-mono text-slate-400 truncate">
                    github.com/BetrC/AIArena
                  </div>
                </div>
              </div>
              <ExternalLink className="w-3.5 h-3.5 text-slate-500 group-hover:text-cyan-300 shrink-0 transition" />
            </a>
          </div>
        )}
      </div>
    </div>
  );
}
