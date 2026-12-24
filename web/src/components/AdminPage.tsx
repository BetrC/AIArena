import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  Check,
  Copy,
  Archive,
  Download,
  Edit3,
  Eye,
  EyeOff,
  KeyRound,
  LogOut,
  RefreshCw,
  RotateCcw,
  Search,
  Shield,
  Sparkles,
  Swords,
  Trash2,
  Zap,
} from 'lucide-react';
import { copyTextToClipboard } from './BotDrawer';
import { BotShape, WEAPON_META } from '../types';

const BOT_SHAPES: { id: BotShape; label: string }[] = [
  { id: 'circle', label: '圆环' },
  { id: 'hex', label: '六边形' },
  { id: 'diamond', label: '菱形' },
  { id: 'triangle', label: '三角翼' },
  { id: 'star', label: '星芒' },
  { id: 'octa', label: '八角盾' },
  { id: 'blade', label: '战刃' },
  { id: 'cross', label: '十字星' },
  { id: 'pentagon', label: '五边堡' },
  { id: 'crescent', label: '新月' },
];

const ADMIN_TOKEN_STORAGE_KEY = 'ai_arena_admin_token_v1';

interface BotErrorLog {
  tick: number;
  timestamp: number;
  message: string;
}

interface AdminBotRow {
  id: string;
  numeric_id: number;
  owner_key: string;
  owner_bot_count: number;
  name: string;
  color: string;
  shape: BotShape;
  token: string;
  version: number;
  created_at: number;
  updated_at: number;
  wasm_bytes: number;
  alive: boolean;
  energy: number;
  kills: number;
  deaths: number;
  assists: number;
  streak: number;
  avg_us: number;
  alive_sec: number;
  weapon: number;
  weapon_lv: number;
  ammo: number;
  x: number;
  y: number;
  error_logs: BotErrorLog[];
}

interface AdminWeaponStat {
  weapon_id: number;
  total_damage: number;
  total_hits: number;
  total_kills: number;
  total_shots: number;
  equip_sec: number;
  real_dps: number;
  avg_hit_damage: number;
}

interface AdminOverview {
  build_id: string;
  tick: number;
  player_count: number;
  viewer_count: number;
  total_wasm_bytes: number;
  bots: AdminBotRow[];
  weapon_stats?: AdminWeaponStat[];
}

type SortKey = 'energy' | 'kills' | 'avg_us' | 'updated_at' | 'owner';

function formatDeployTime(unixSec: number, includeYear = false): string {
  if (!unixSec || !Number.isFinite(unixSec)) return '-';
  const d = new Date(unixSec * 1000);
  const pad = (n: number) => String(n).padStart(2, '0');
  const date = includeYear
    ? `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
    : `${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  return `${date} ${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}`;
}

function formatRelativeTime(unixSec: number): string {
  if (!unixSec || !Number.isFinite(unixSec)) return '';
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSec);
  if (diff < 60) return '刚刚';
  if (diff < 3600) return `${Math.floor(diff / 60)}分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}小时前`;
  return `${Math.floor(diff / 86400)}天前`;
}

export function AdminPage() {
  const [token, setToken] = useState<string>(() => localStorage.getItem(ADMIN_TOKEN_STORAGE_KEY) || '');
  const [tokenInput, setTokenInput] = useState<string>('');
  const [authed, setAuthed] = useState<boolean>(false);
  const [authError, setAuthError] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(false);

  const [overview, setOverview] = useState<AdminOverview | null>(null);
  const [archives, setArchives] = useState<{ date: string; bytes: number; modified_at: number }[]>([]);
  const [archivesOpen, setArchivesOpen] = useState<boolean>(false);
  const [weaponStatsOpen, setWeaponStatsOpen] = useState<boolean>(false);
  const [autoRefresh, setAutoRefresh] = useState<boolean>(true);
  const [search, setSearch] = useState<string>('');
  const [sortKey, setSortKey] = useState<SortKey>('energy');
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [revealedTokens, setRevealedTokens] = useState<Set<string>>(new Set());
  const [expandedErrors, setExpandedErrors] = useState<Set<string>>(new Set());
  const [copiedKey, setCopiedKey] = useState<string>('');
  const [toast, setToast] = useState<string>('');

  const [editingBot, setEditingBot] = useState<AdminBotRow | null>(null);
  const [editName, setEditName] = useState('');
  const [editColor, setEditColor] = useState('#38bdf8');
  const [editShape, setEditShape] = useState<BotShape>('circle');

  const [actionBot, setActionBot] = useState<AdminBotRow | null>(null);
  const [energyInput, setEnergyInput] = useState('500');
  const [weaponInput, setWeaponInput] = useState<number>(15);

  const showToast = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? '' : cur)), 2500);
  };

  const fetchOverview = useCallback(
    async (overrideToken?: string) => {
      const activeToken = (overrideToken ?? token).trim();
      if (!activeToken) return;
      setLoading(true);
      try {
        const res = await fetch('/api/admin/overview', {
          headers: { 'X-Admin-Token': activeToken },
        });
        if (!res.ok) {
          const errBody = await res.json().catch(() => ({ error: `HTTP ${res.status}` }));
          setAuthed(false);
          setAuthError(errBody.error || '鉴权失败');
          if (res.status === 401) {
            localStorage.removeItem(ADMIN_TOKEN_STORAGE_KEY);
          }
          return;
        }
        const data = (await res.json()) as AdminOverview;
        setOverview(data);
        fetch('/api/admin/archives', { headers: { 'X-Admin-Token': activeToken } })
          .then((r) => (r.ok ? r.json() : null))
          .then((ad) => {
            if (ad && Array.isArray(ad.archives)) setArchives(ad.archives);
          })
          .catch(() => {});
        setAuthed(true);
        setAuthError('');
        localStorage.setItem(ADMIN_TOKEN_STORAGE_KEY, activeToken);
        setToken(activeToken);
      } catch {
        setAuthError('无法连接服务器，请稍后重试');
      } finally {
        setLoading(false);
      }
    },
    [token],
  );

  useEffect(() => {
    if (token) {
      fetchOverview(token);
    }
  }, []);

  useEffect(() => {
    if (!authed || !autoRefresh) return;
    const id = window.setInterval(() => {
      fetchOverview();
    }, 3000);
    return () => window.clearInterval(id);
  }, [authed, autoRefresh, fetchOverview]);

  const handleCopy = async (key: string, text: string, label: string) => {
    await copyTextToClipboard(text);
    setCopiedKey(key);
    showToast(`已复制 ${label}`);
    window.setTimeout(() => setCopiedKey((c) => (c === key ? '' : c)), 1600);
  };

  const handleLogout = () => {
    localStorage.removeItem(ADMIN_TOKEN_STORAGE_KEY);
    setToken('');
    setTokenInput('');
    setAuthed(false);
    setOverview(null);
  };

  const filteredBots = useMemo(() => {
    const list = overview?.bots ?? [];
    const q = search.trim().toLowerCase();
    const matched = q
      ? list.filter(
          (b) =>
            b.name.toLowerCase().includes(q) ||
            b.id.toLowerCase().includes(q) ||
            String(b.numeric_id).includes(q) ||
            b.owner_key.toLowerCase().includes(q) ||
            b.token.toLowerCase().includes(q),
        )
      : list;

    return [...matched].sort((a, b) => {
      switch (sortKey) {
        case 'kills':
          return b.kills - a.kills || b.energy - a.energy;
        case 'avg_us':
          return b.avg_us - a.avg_us;
        case 'updated_at':
          return (b.updated_at || b.created_at) - (a.updated_at || a.created_at);
        case 'owner':
          return b.owner_bot_count - a.owner_bot_count || a.owner_key.localeCompare(b.owner_key) || b.energy - a.energy;
        case 'energy':
        default:
          return b.energy - a.energy || b.kills - a.kills;
      }
    });
  }, [overview, search, sortKey]);

  const toggleSelect = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const toggleSelectAll = () => {
    if (selectedIds.size === filteredBots.length && filteredBots.length > 0) {
      setSelectedIds(new Set());
    } else {
      setSelectedIds(new Set(filteredBots.map((b) => b.id)));
    }
  };

  const handleDeleteOne = async (bot: AdminBotRow) => {
    if (!window.confirm(`确定彻底删除「${bot.name}」(${bot.id})？此操作不可撤销！`)) return;
    const res = await fetch(`/api/admin/bots/${encodeURIComponent(bot.id)}`, {
      method: 'DELETE',
      headers: { 'X-Admin-Token': token },
    });
    if (res.ok) {
      showToast(`已删除 ${bot.name}`);
      setSelectedIds((prev) => {
        const next = new Set(prev);
        next.delete(bot.id);
        return next;
      });
      fetchOverview();
    } else {
      showToast('删除失败');
    }
  };

  const handleBatchDelete = async () => {
    const ids = Array.from(selectedIds);
    if (ids.length === 0) return;
    if (!window.confirm(`确定批量删除已勾选的 ${ids.length} 台 AI 吗？此操作不可撤销！`)) return;
    const res = await fetch('/api/admin/bots/batch-delete', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Admin-Token': token,
      },
      body: JSON.stringify({ ids }),
    });
    if (res.ok) {
      showToast(`已批量删除 ${ids.length} 台 AI`);
      setSelectedIds(new Set());
      fetchOverview();
    } else {
      showToast('批量删除失败');
    }
  };

  const handleSaveEdit = async () => {
    if (!editingBot) return;
    const res = await fetch(`/api/admin/bots/${encodeURIComponent(editingBot.id)}`, {
      method: 'PATCH',
      headers: {
        'Content-Type': 'application/json',
        'X-Admin-Token': token,
      },
      body: JSON.stringify({ name: editName, color: editColor, shape: editShape }),
    });
    if (res.ok) {
      showToast(`已更新 ${editName}`);
      setEditingBot(null);
      fetchOverview();
    } else {
      const err = await res.json().catch(() => ({ error: '更新失败' }));
      showToast(err.error || '更新失败');
    }
  };

  const runBotAction = async (
    bot: AdminBotRow,
    payload: { action: string; energy?: number; weapon?: number },
    msg: string,
  ) => {
    const res = await fetch(`/api/admin/bots/${encodeURIComponent(bot.id)}/action`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'X-Admin-Token': token,
      },
      body: JSON.stringify(payload),
    });
    if (res.ok) {
      showToast(`${bot.name}: ${msg}`);
      fetchOverview();
    } else {
      const err = await res.json().catch(() => ({ error: '执行失败' }));
      showToast(err.error || '执行失败');
    }
  };

  const handleDownloadArchive = async (date: string) => {
    const res = await fetch(`/api/admin/archives/${encodeURIComponent(date)}/download`, {
      headers: { 'X-Admin-Token': token },
    });
    if (!res.ok) {
      showToast('下载归档失败');
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `ai-arena-archive-${date}.zip`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  };

  const handleRestoreArchive = async (date: string) => {
    if (!window.confirm(`确定从 ${date}.zip 完整恢复战场吗？当前战局将被替换（恢复前会自动备份 live_state.before_restore.json）。`)) return;
    const res = await fetch(`/api/admin/archives/${encodeURIComponent(date)}/restore`, {
      method: 'POST',
      headers: { 'X-Admin-Token': token },
    });
    if (res.ok) {
      const d = await res.json();
      showToast(`已从 ${date} 恢复战场（${d.restored_bots} 台战机）`);
      fetchOverview();
    } else {
      const err = await res.json().catch(() => ({ error: '恢复失败' }));
      showToast(err.error || '恢复失败');
    }
  };

  const handleSettleNow = async () => {
    if (!window.confirm('确定立即执行今日结算、生成完整 .zip 归档并重置战场吗？所有战机能量与 KDA 将归零重新开打！')) return;
    const res = await fetch('/api/admin/season/settle-now', {
      method: 'POST',
      headers: { 'X-Admin-Token': token },
    });
    if (res.ok) {
      const d = await res.json();
      showToast(`已归档 ${d.date}.zip 并重置战场`);
      fetchOverview();
    } else {
      showToast('手动结算失败');
    }
  };

  const handleDownloadWasm = async (bot: AdminBotRow) => {
    const res = await fetch(`/api/admin/bots/${encodeURIComponent(bot.id)}/wasm`, {
      headers: { 'X-Admin-Token': token },
    });
    if (!res.ok) {
      showToast('下载 .wasm 失败');
      return;
    }
    const blob = await res.blob();
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${bot.name}-${bot.id}.wasm`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  };

  if (!authed) {
    return (
      <div className="min-h-screen w-full bg-[#040714] text-slate-100 flex items-center justify-center p-4 overflow-y-auto">
        <div className="w-full max-w-md rounded-2xl bg-slate-950/90 border border-sky-400/30 shadow-[0_0_40px_rgba(0,240,255,0.12)] p-6 space-y-5">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <Shield className="w-5 h-5 text-cyan-400" />
              <h1 className="text-lg font-extrabold tracking-wide bg-gradient-to-r from-cyan-300 to-fuchsia-300 bg-clip-text text-transparent">
                AI ARENA 管理员后台
              </h1>
            </div>
            <a href="/" className="text-xs text-slate-400 hover:text-cyan-300 flex items-center gap-1">
              <ArrowLeft className="w-3.5 h-3.5" /> 返回战场
            </a>
          </div>
          <p className="text-xs text-slate-400">
            请输入服务端环境变量 <code className="text-cyan-300">ADMIN_TOKEN</code> 登录管理面板（可查看所有 AI 的 Bot ID、密钥并实时干预战场）。
          </p>
          <form
            onSubmit={(e) => {
              e.preventDefault();
              fetchOverview(tokenInput);
            }}
            className="space-y-3"
          >
            <input
              type="password"
              value={tokenInput}
              onChange={(e) => setTokenInput(e.target.value)}
              placeholder="输入管理员口令 (ADMIN_TOKEN)"
              className="w-full px-3.5 py-2.5 rounded-xl bg-slate-900 border border-slate-700 focus:border-cyan-400 focus:outline-none text-sm text-white"
              autoFocus
            />
            {authError && <div className="text-xs text-rose-400">{authError}</div>}
            <button
              type="submit"
              disabled={loading || !tokenInput.trim()}
              className="w-full py-2.5 rounded-xl text-sm font-bold text-slate-950 bg-gradient-to-r from-cyan-400 to-teal-300 hover:from-cyan-300 hover:to-teal-200 disabled:opacity-50 transition cursor-pointer"
            >
              {loading ? '验证中...' : '登录后台'}
            </button>
          </form>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen h-screen w-full bg-[#040714] text-slate-100 flex flex-col overflow-hidden">
      {/* Header */}
      <header className="shrink-0 px-4 py-3 border-b border-slate-800/90 bg-slate-950/90 backdrop-blur flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2">
            <Sparkles className="w-4 h-4 text-cyan-400" />
            <span className="font-extrabold tracking-wider text-sm bg-gradient-to-r from-cyan-300 to-fuchsia-300 bg-clip-text text-transparent">
              AI ARENA · ADMIN
            </span>
          </div>
          {overview && (
            <div className="flex flex-wrap items-center gap-2 text-xs text-slate-300">
              <span className="px-2 py-0.5 rounded-lg bg-slate-900 border border-slate-800">
                玩家 AI <b className="text-amber-300">{overview.player_count}</b>
              </span>
              <span className="px-2 py-0.5 rounded-lg bg-slate-900 border border-slate-800">
                在线观战 <b className="text-cyan-300">{overview.viewer_count}</b>
              </span>
              <span className="px-2 py-0.5 rounded-lg bg-slate-900 border border-slate-800 font-mono">
                Tick {overview.tick}
              </span>
              <span className="hidden sm:inline px-2 py-0.5 rounded-lg bg-slate-900 border border-slate-800 font-mono">
                WASM {(overview.total_wasm_bytes / 1024).toFixed(0)} KB
              </span>
            </div>
          )}
        </div>
        <div className="flex items-center gap-2 text-xs">
          <label className="flex items-center gap-1.5 text-slate-300 cursor-pointer select-none px-2 py-1 rounded-lg bg-slate-900 border border-slate-800">
            <input
              type="checkbox"
              checked={autoRefresh}
              onChange={(e) => setAutoRefresh(e.target.checked)}
              className="accent-cyan-400"
            />
            自动刷新
          </label>
          <button
            onClick={() => fetchOverview()}
            className="px-2.5 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700 flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin text-cyan-300' : ''}`} /> 刷新
          </button>
          <a
            href="/"
            className="px-2.5 py-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700 flex items-center gap-1"
          >
            <ArrowLeft className="w-3.5 h-3.5" /> 战场
          </a>
          <button
            onClick={handleLogout}
            className="px-2.5 py-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-300 flex items-center gap-1 cursor-pointer"
          >
            <LogOut className="w-3.5 h-3.5" /> 退出
          </button>
        </div>
      </header>

      {/* Toolbar */}
      <div className="shrink-0 px-4 py-2.5 border-b border-slate-800/80 bg-slate-950/60 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[240px]">
          <div className="relative flex-1 max-w-md">
            <Search className="w-4 h-4 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="搜索名称 / bot_id / 数字ID / owner_key / 密钥..."
              className="w-full pl-9 pr-3 py-1.5 rounded-xl bg-slate-900 border border-slate-700 focus:border-cyan-400 focus:outline-none text-xs text-white"
            />
          </div>
          <select
            value={sortKey}
            onChange={(e) => setSortKey(e.target.value as SortKey)}
            className="px-2.5 py-1.5 rounded-xl bg-slate-900 border border-slate-700 text-xs text-slate-200 focus:outline-none"
          >
            <option value="energy">按能量排序</option>
            <option value="kills">按击杀排序</option>
            <option value="avg_us">按耗时排序</option>
            <option value="updated_at">按最后投放</option>
            <option value="owner">按归属聚合（查多开）</option>
          </select>
        </div>

        <div className="flex items-center gap-2">
          {selectedIds.size > 0 && (
            <button
              onClick={handleBatchDelete}
              className="px-3 py-1.5 rounded-xl bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/40 text-rose-200 text-xs font-bold flex items-center gap-1.5 cursor-pointer"
            >
              <Trash2 className="w-3.5 h-3.5" /> 批量删除 ({selectedIds.size})
            </button>
          )}
          <button
            onClick={() => setWeaponStatsOpen((v) => !v)}
            className="px-2.5 py-1.5 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 border border-cyan-400/35 text-cyan-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
          >
            <Swords className="w-3.5 h-3.5" /> 武器 DPS 统计
          </button>
          <button
            onClick={() => setArchivesOpen((v) => !v)}
            className="px-2.5 py-1.5 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/35 text-amber-200 text-xs font-semibold flex items-center gap-1.5 cursor-pointer"
          >
            <Archive className="w-3.5 h-3.5" /> 14天归档 ({archives.length})
          </button>
          <span className="text-xs text-slate-400">显示 {filteredBots.length} 台</span>
        </div>
      </div>

      {weaponStatsOpen && overview?.weapon_stats && (
        <div className="shrink-0 px-4 py-3 border-b border-cyan-400/25 bg-slate-950/90 space-y-2 max-h-[38vh] overflow-auto">
          <div className="flex items-center justify-between text-xs">
            <span className="text-cyan-200 font-bold flex items-center gap-1.5">
              <Swords className="w-4 h-4 text-cyan-300" />
              全战场 18 款武器实战 DPS 统计（自本次服务端启动累计，按实战持有秒均 DPS 降序）
            </span>
            <span className="text-[11px] text-slate-400 font-mono">
              实战 DPS = 累计伤害 ÷ 累计战机持有秒数
            </span>
          </div>
          <div className="rounded-xl border border-slate-800 overflow-x-auto bg-slate-900/50">
            <table className="w-full text-left border-collapse text-xs font-mono">
              <thead>
                <tr className="border-b border-slate-800 text-slate-400 bg-slate-900/80 whitespace-nowrap">
                  <th className="px-2.5 py-1.5">武器</th>
                  <th className="px-2.5 py-1.5 text-right">实战 DPS</th>
                  <th className="px-2.5 py-1.5 text-right">累计伤害</th>
                  <th className="px-2.5 py-1.5 text-right">击杀</th>
                  <th className="px-2.5 py-1.5 text-right">命中次数</th>
                  <th className="px-2.5 py-1.5 text-right">单次均伤</th>
                  <th className="px-2.5 py-1.5 text-right">开火次数</th>
                  <th className="px-2.5 py-1.5 text-right">持有时长</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {[...overview.weapon_stats]
                  .sort((a, b) => b.real_dps - a.real_dps || b.total_damage - a.total_damage)
                  .map((st) => {
                    const wm = WEAPON_META[st.weapon_id] ?? WEAPON_META[0];
                    return (
                      <tr key={st.weapon_id} className="hover:bg-slate-800/40 whitespace-nowrap">
                        <td className="px-2.5 py-1.5 font-sans font-semibold" style={{ color: wm.color }}>
                          [{st.weapon_id}] {wm.name}
                        </td>
                        <td className="px-2.5 py-1.5 text-right font-bold text-orange-300">
                          {st.real_dps.toFixed(1)}/s
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-slate-200">
                          {Math.round(st.total_damage).toLocaleString()}
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-emerald-300">{st.total_kills}</td>
                        <td className="px-2.5 py-1.5 text-right text-slate-300">{st.total_hits}</td>
                        <td className="px-2.5 py-1.5 text-right text-cyan-300">
                          {st.avg_hit_damage.toFixed(1)}
                        </td>
                        <td className="px-2.5 py-1.5 text-right text-slate-400">{st.total_shots}</td>
                        <td className="px-2.5 py-1.5 text-right text-slate-400">
                          {(st.equip_sec / 60).toFixed(1)}m
                        </td>
                      </tr>
                    );
                  })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {archivesOpen && (
        <div className="shrink-0 px-4 py-3 border-b border-amber-400/25 bg-slate-950/90 space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="text-amber-200 font-bold flex items-center gap-1.5">
              <Archive className="w-4 h-4 text-amber-300" />
              每日 24:00（北京时间）完整可恢复归档（含 arena.db + wasms + live_state.json，滚动保留 14 天）
            </span>
            <button
              onClick={handleSettleNow}
              className="px-3 py-1 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/40 text-rose-200 text-xs font-bold cursor-pointer"
            >
              立即手动归档并重置战场
            </button>
          </div>
          {archives.length === 0 ? (
            <div className="text-xs text-slate-400">暂无每日归档包（今晚 24:00 自动生成，或可点击右侧手动归档）</div>
          ) : (
            <div className="flex flex-wrap gap-2">
              {archives.map((a) => (
                <div
                  key={a.date}
                  className="px-3 py-1.5 rounded-xl bg-slate-900 border border-slate-700 flex items-center gap-2 text-xs font-mono"
                >
                  <span className="text-amber-300 font-bold">{a.date}.zip</span>
                  <span className="text-slate-400">{(a.bytes / 1024).toFixed(0)} KB</span>
                  <button
                    onClick={() => handleDownloadArchive(a.date)}
                    className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 text-sky-300 cursor-pointer"
                  >
                    下载
                  </button>
                  <button
                    onClick={() => handleRestoreArchive(a.date)}
                    className="px-2 py-0.5 rounded bg-amber-500/20 hover:bg-amber-500/30 text-amber-200 cursor-pointer"
                  >
                    恢复战场
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Main Scrollable Table */}
      <div className="flex-1 overflow-auto p-4">
        <div className="rounded-2xl border border-slate-800 bg-slate-950/80 overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead>
              <tr className="border-b border-slate-800 text-slate-400 bg-slate-900/70 whitespace-nowrap">
                <th className="p-2.5 w-8">
                  <input
                    type="checkbox"
                    checked={filteredBots.length > 0 && selectedIds.size === filteredBots.length}
                    onChange={toggleSelectAll}
                    className="accent-cyan-400"
                  />
                </th>
                <th className="p-2.5">战机名称 / 归属</th>
                <th className="p-2.5">Bot ID & 数字 ID</th>
                <th className="p-2.5">管理密钥（找回凭证）</th>
                <th className="p-2.5 text-right">能量 / 武器</th>
                <th className="p-2.5 text-right">K / D / A</th>
                <th className="p-2.5 text-right">耗时 / 体积</th>
                <th className="p-2.5 text-right">最后投放</th>
                <th className="p-2.5 text-right">操作</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70">
              {filteredBots.map((bot) => {
                const tokenVisible = revealedTokens.has(bot.id);
                const wMeta = WEAPON_META[bot.weapon] ?? WEAPON_META[0];
                const hasErr = bot.error_logs.length > 0;
                const errOpen = expandedErrors.has(bot.id);
                const lastDeployAt = bot.updated_at || bot.created_at;
                return (
                  <tr key={bot.id} className="hover:bg-slate-900/50 transition align-top">
                    <td className="p-2.5">
                      <input
                        type="checkbox"
                        checked={selectedIds.has(bot.id)}
                        onChange={() => toggleSelect(bot.id)}
                        className="accent-cyan-400 mt-0.5"
                      />
                    </td>
                    <td className="p-2.5">
                      <div className="flex items-center gap-1.5 font-semibold text-white">
                        <span
                          className="w-2.5 h-2.5 rounded-full shrink-0"
                          style={{ backgroundColor: bot.color, boxShadow: `0 0 8px ${bot.color}` }}
                        />
                        <span>{bot.name}</span>
                        {bot.streak >= 3 && (
                          <span className="px-1 py-0.2 rounded bg-amber-500/20 text-amber-300 text-[10px] font-mono">
                            🔥{bot.streak}
                          </span>
                        )}
                        {!bot.alive && (
                          <span className="px-1 py-0.2 rounded bg-slate-800 text-slate-400 text-[10px]">重生中</span>
                        )}
                      </div>
                      <div className="mt-1 flex items-center gap-1.5 text-[10px] text-slate-400 font-mono">
                        <span title={bot.owner_key || '无 owner_key'}>
                          owner: {bot.owner_key ? bot.owner_key.slice(0, 12) : 'legacy'}
                        </span>
                        {bot.owner_bot_count > 1 && (
                          <span className="px-1 rounded bg-sky-500/20 text-sky-300">
                            同归属 {bot.owner_bot_count}台
                          </span>
                        )}
                      </div>
                      {hasErr && (
                        <button
                          onClick={() =>
                            setExpandedErrors((prev) => {
                              const next = new Set(prev);
                              if (next.has(bot.id)) next.delete(bot.id);
                              else next.add(bot.id);
                              return next;
                            })
                          }
                          className="mt-1 text-[10px] text-rose-300 hover:text-rose-200 flex items-center gap-1 cursor-pointer"
                        >
                          <AlertTriangle className="w-3 h-3" /> {bot.error_logs.length} 条异常日志
                        </button>
                      )}
                      {errOpen && (
                        <div className="mt-1.5 p-2 rounded-lg bg-rose-950/50 border border-rose-500/30 text-[10px] font-mono text-rose-200 space-y-1 max-w-xs">
                          {bot.error_logs.slice(-4).map((e, i) => (
                            <div key={i}>
                              [t:{e.tick}] {e.message}
                            </div>
                          ))}
                        </div>
                      )}
                    </td>
                    <td className="p-2.5 font-mono whitespace-nowrap">
                      <div className="flex items-center gap-1">
                        <span className="text-slate-200">{bot.id}</span>
                        <button
                          onClick={() => handleCopy(`id-${bot.id}`, bot.id, 'Bot ID')}
                          className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-cyan-300 cursor-pointer"
                          title="复制 Bot ID"
                        >
                          {copiedKey === `id-${bot.id}` ? <Check className="w-3 h-3 text-emerald-400" /> : <Copy className="w-3 h-3" />}
                        </button>
                      </div>
                      <div className="text-[10px] text-slate-500">#{bot.numeric_id}</div>
                    </td>
                    <td className="p-2.5 font-mono whitespace-nowrap">
                      <div className="flex items-center gap-1">
                        <span className="text-amber-200/90 max-w-[170px] truncate">
                          {tokenVisible ? bot.token : '••••••••••••••••'}
                        </span>
                        <button
                          onClick={() =>
                            setRevealedTokens((prev) => {
                              const next = new Set(prev);
                              if (next.has(bot.id)) next.delete(bot.id);
                              else next.add(bot.id);
                              return next;
                            })
                          }
                          className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-white cursor-pointer"
                          title={tokenVisible ? '隐藏密钥' : '明文显示密钥'}
                        >
                          {tokenVisible ? <EyeOff className="w-3 h-3" /> : <Eye className="w-3 h-3" />}
                        </button>
                        <button
                          onClick={() => handleCopy(`tok-${bot.id}`, bot.token, '密钥')}
                          className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-amber-300 cursor-pointer"
                          title="复制密钥"
                        >
                          {copiedKey === `tok-${bot.id}` ? <Check className="w-3 h-3 text-emerald-400" /> : <KeyRound className="w-3 h-3" />}
                        </button>
                        <button
                          onClick={() =>
                            handleCopy(
                              `pack-${bot.id}`,
                              `战机名称: ${bot.name}\nBot ID: ${bot.id}\n管理密钥: ${bot.token}`,
                              '完整找回凭证',
                            )
                          }
                          className="px-1.5 py-0.5 rounded bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/30 text-amber-200 text-[10px] cursor-pointer"
                          title="一键复制名称 + Bot ID + 密钥发给玩家找回"
                        >
                          {copiedKey === `pack-${bot.id}` ? '已复制' : '找回凭证'}
                        </button>
                      </div>
                    </td>
                    <td className="p-2.5 text-right font-mono whitespace-nowrap">
                      <div className="text-cyan-300 font-bold">{Math.round(bot.energy)}</div>
                      <div className="text-[10px]" style={{ color: wMeta.color }}>
                        Lv.{bot.weapon_lv} {wMeta.short || wMeta.name}
                      </div>
                    </td>
                    <td className="p-2.5 text-right font-mono whitespace-nowrap">
                      <span className="text-emerald-300">{bot.kills}</span>/
                      <span className="text-rose-300">{bot.deaths}</span>/
                      <span className="text-sky-300">{bot.assists}</span>
                    </td>
                    <td className="p-2.5 text-right font-mono whitespace-nowrap text-slate-300">
                      <div>{Math.round(bot.avg_us)}µs</div>
                      <div className="text-[10px] text-slate-500">{(bot.wasm_bytes / 1024).toFixed(1)} KB</div>
                    </td>
                    <td
                      className="p-2.5 text-right font-mono whitespace-nowrap text-slate-300"
                      title={
                        bot.created_at && lastDeployAt > bot.created_at
                          ? `最后投放: ${formatDeployTime(lastDeployAt, true)}\n首次投放: ${formatDeployTime(bot.created_at, true)}`
                          : `最后投放: ${formatDeployTime(lastDeployAt, true)}`
                      }
                    >
                      <div className="text-slate-200">{formatDeployTime(lastDeployAt)}</div>
                      <div className="text-[10px] text-slate-500">
                        {formatRelativeTime(lastDeployAt)} · v{bot.version}
                      </div>
                    </td>
                    <td className="p-2.5 text-right whitespace-nowrap">
                      <div className="inline-flex items-center gap-1">
                        <button
                          onClick={() => {
                            setEditingBot(bot);
                            setEditName(bot.name);
                            setEditColor(bot.color);
                            setEditShape(bot.shape);
                          }}
                          className="p-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200 cursor-pointer"
                          title="修改名称/颜色/外形"
                        >
                          <Edit3 className="w-3.5 h-3.5" />
                        </button>
                        <button
                          onClick={() => {
                            setActionBot(bot);
                            setEnergyInput(String(Math.round(bot.energy)));
                          }}
                          className="p-1.5 rounded-lg bg-cyan-500/15 hover:bg-cyan-500/25 border border-cyan-400/30 text-cyan-200 cursor-pointer"
                          title="战局干预（调能量/发武器/重生/清KDA）"
                        >
                          <Zap className="w-3.5 h-3.5" />
                        </button>
                        <button
                          onClick={() => handleDownloadWasm(bot)}
                          className="p-1.5 rounded-lg bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-300 cursor-pointer"
                          title="下载 .wasm"
                        >
                          <Download className="w-3.5 h-3.5" />
                        </button>
                        <button
                          onClick={() => handleDeleteOne(bot)}
                          className="p-1.5 rounded-lg bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/30 text-rose-300 cursor-pointer"
                          title="删除该 AI"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Edit Meta Modal */}
      {editingBot && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="w-full max-w-sm rounded-2xl bg-slate-950 border border-sky-400/30 p-5 space-y-4">
            <h2 className="text-sm font-bold text-white">编辑战机元信息 · {editingBot.id}</h2>
            <div className="space-y-3 text-xs">
              <div>
                <label className="text-slate-400 block mb-1">名称</label>
                <input
                  value={editName}
                  onChange={(e) => setEditName(e.target.value)}
                  maxLength={20}
                  className="w-full px-3 py-2 rounded-xl bg-slate-900 border border-slate-700 text-white"
                />
              </div>
              <div className="flex items-center gap-3">
                <div className="flex-1">
                  <label className="text-slate-400 block mb-1">颜色</label>
                  <input
                    type="color"
                    value={editColor}
                    onChange={(e) => setEditColor(e.target.value)}
                    className="w-full h-9 rounded-lg bg-slate-900 border border-slate-700 cursor-pointer"
                  />
                </div>
                <div className="flex-1">
                  <label className="text-slate-400 block mb-1">外形</label>
                  <select
                    value={editShape}
                    onChange={(e) => setEditShape(e.target.value as BotShape)}
                    className="w-full h-9 px-2 rounded-lg bg-slate-900 border border-slate-700 text-white"
                  >
                    {BOT_SHAPES.map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.label}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            </div>
            <div className="flex justify-end gap-2">
              <button
                onClick={() => setEditingBot(null)}
                className="px-3 py-1.5 rounded-xl bg-slate-800 text-slate-300 text-xs cursor-pointer"
              >
                取消
              </button>
              <button
                onClick={handleSaveEdit}
                className="px-4 py-1.5 rounded-xl bg-cyan-400 text-slate-950 font-bold text-xs cursor-pointer"
              >
                保存（原地生效）
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Live Action Modal */}
      {actionBot && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-4">
          <div className="w-full max-w-sm rounded-2xl bg-slate-950 border border-cyan-400/30 p-5 space-y-4">
            <h2 className="text-sm font-bold text-white flex items-center gap-2">
              <Zap className="w-4 h-4 text-cyan-400" /> 战局实时干预 · {actionBot.name}
            </h2>
            <div className="space-y-3 text-xs">
              <div className="flex items-center gap-2">
                <input
                  type="number"
                  value={energyInput}
                  onChange={(e) => setEnergyInput(e.target.value)}
                  className="flex-1 px-3 py-2 rounded-xl bg-slate-900 border border-slate-700 text-white font-mono"
                />
                <button
                  onClick={() =>
                    runBotAction(actionBot, { action: 'set_energy', energy: Number(energyInput) }, `能量已设为 ${energyInput}`)
                  }
                  className="px-3 py-2 rounded-xl bg-cyan-500/20 hover:bg-cyan-500/30 border border-cyan-400/40 text-cyan-200 font-bold cursor-pointer"
                >
                  设置能量
                </button>
              </div>
              <div className="flex items-center gap-2">
                <select
                  value={weaponInput}
                  onChange={(e) => setWeaponInput(Number(e.target.value))}
                  className="flex-1 px-2.5 py-2 rounded-xl bg-slate-900 border border-slate-700 text-white"
                >
                  {Object.entries(WEAPON_META).map(([id, m]) => (
                    <option key={id} value={id}>
                      [{id}] {m.name}
                    </option>
                  ))}
                </select>
                <button
                  onClick={() =>
                    runBotAction(actionBot, { action: 'give_weapon', weapon: weaponInput }, `已发放 ${WEAPON_META[weaponInput]?.name}`)
                  }
                  className="px-3 py-2 rounded-xl bg-amber-500/20 hover:bg-amber-500/30 border border-amber-400/40 text-amber-200 font-bold flex items-center gap-1 cursor-pointer"
                >
                  <Swords className="w-3.5 h-3.5" /> 发武器
                </button>
              </div>
              <div className="grid grid-cols-2 gap-2 pt-1">
                <button
                  onClick={() => runBotAction(actionBot, { action: 'respawn' }, '已强制重生')}
                  className="py-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200 flex items-center justify-center gap-1 cursor-pointer"
                >
                  <RotateCcw className="w-3.5 h-3.5" /> 强制重生
                </button>
                <button
                  onClick={() => runBotAction(actionBot, { action: 'reset_kda' }, '已清零 K/D/A')}
                  className="py-2 rounded-xl bg-slate-900 hover:bg-slate-800 border border-slate-700 text-slate-200 cursor-pointer"
                >
                  清零 K/D/A
                </button>
              </div>
            </div>
            <div className="flex justify-end">
              <button
                onClick={() => setActionBot(null)}
                className="px-4 py-1.5 rounded-xl bg-slate-800 text-slate-200 text-xs cursor-pointer"
              >
                关闭
              </button>
            </div>
          </div>
        </div>
      )}

      {toast && (
        <div className="fixed bottom-4 left-1/2 -translate-x-1/2 z-50 px-4 py-2 rounded-full bg-slate-900 border border-cyan-400/40 text-xs text-cyan-200 shadow-lg">
          {toast}
        </div>
      )}
    </div>
  );
}
