import { useEffect, useState } from 'react';
import { Calendar, Clock, Crown, Flame, Skull, Trophy, X } from 'lucide-react';
import type { LeaderboardEntry } from '../types';

interface DailySeason {
  date: string;
  settled_at: number;
  player_count: number;
  top10: LeaderboardEntry[];
  kill_top10?: LeaderboardEntry[];
  damage_top10?: LeaderboardEntry[];
}

interface HistoryResponse {
  current_beijing_date: string;
  next_reset_at: number;
  retention_days: number;
  seasons: DailySeason[];
}

interface Props {
  open: boolean;
  onClose: () => void;
}

function formatCountdown(targetSec: number, nowSec: number): string {
  const diff = Math.max(0, Math.floor(targetSec - nowSec));
  const h = Math.floor(diff / 3600);
  const m = Math.floor((diff % 3600) / 60);
  const s = diff % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
}

export function HistoryLeaderboardModal({ open, onClose }: Props) {
  const [data, setData] = useState<HistoryResponse | null>(null);
  const [selectedDate, setSelectedDate] = useState<string>('');
  const [boardMode, setBoardMode] = useState<'energy' | 'kills' | 'damage'>('energy');
  const [loading, setLoading] = useState(false);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));

  useEffect(() => {
    if (!open) return;
    setLoading(true);
    fetch('/api/history/leaderboard?days=7')
      .then((r) => r.json())
      .then((res: HistoryResponse) => {
        setData(res);
        if (res.seasons.length > 0) {
          setSelectedDate((prev) =>
            res.seasons.some((s) => s.date === prev) ? prev : res.seasons[0].date,
          );
        }
      })
      .catch(() => {})
      .finally(() => setLoading(false));
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const t = window.setInterval(() => setNowSec(Math.floor(Date.now() / 1000)), 1000);
    return () => window.clearInterval(t);
  }, [open]);

  if (!open) return null;

  const activeSeason = data?.seasons.find((s) => s.date === selectedDate) ?? data?.seasons[0] ?? null;
  const activeRows = !activeSeason
    ? []
    : boardMode === 'damage'
      ? (activeSeason.damage_top10 ?? [])
      : boardMode === 'kills'
        ? (activeSeason.kill_top10 && activeSeason.kill_top10.length > 0
            ? activeSeason.kill_top10
            : [...activeSeason.top10].sort((a, b) => b.kills - a.kills || b.energy - a.energy))
        : activeSeason.top10;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-3 md:p-6"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl max-h-[86vh] flex flex-col rounded-2xl bg-slate-950/95 border border-amber-400/35 shadow-[0_0_50px_rgba(251,191,36,0.16)] overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="shrink-0 px-4 py-3.5 border-b border-slate-800/90 flex items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 min-w-0">
            <Trophy className="w-5 h-5 text-amber-300 shrink-0" />
            <div>
              <h2 className="text-sm md:text-base font-extrabold text-white tracking-wide">
                历史霸主榜 · 近 7 天每日结算
              </h2>
              <p className="text-[11px] text-slate-400">
                每日北京时间 24:00 自动结算前十并重置战场 · 完整快照归档滚动保留 {data?.retention_days ?? 14} 天
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1.5 rounded-xl bg-slate-900 hover:bg-slate-800 text-slate-400 hover:text-white cursor-pointer shrink-0"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Countdown Banner */}
        {data && (
          <div className="shrink-0 px-4 py-2 bg-amber-500/10 border-b border-amber-400/20 flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="text-amber-200/90 flex items-center gap-1.5">
              <Calendar className="w-3.5 h-3.5 text-amber-300" />
              当前赛季日期（北京时间）：<b className="font-mono text-amber-300">{data.current_beijing_date}</b>
            </span>
            <span className="text-slate-200 font-mono flex items-center gap-1.5">
              <Clock className="w-3.5 h-3.5 text-cyan-300" />
              距离 24:00 结算重置：
              <b className="text-cyan-300">{formatCountdown(data.next_reset_at, nowSec)}</b>
            </span>
          </div>
        )}

        {/* Date Tabs */}
        {data && data.seasons.length > 0 && (
          <div className="shrink-0 px-4 py-2.5 border-b border-slate-800/80 flex items-center gap-1.5 overflow-x-auto">
            {data.seasons.map((s) => {
              const active = s.date === activeSeason?.date;
              return (
                <button
                  key={s.date}
                  onClick={() => setSelectedDate(s.date)}
                  className={`px-3 py-1.5 rounded-xl text-xs font-mono whitespace-nowrap transition cursor-pointer ${
                    active
                      ? 'bg-amber-400/20 border border-amber-300/60 text-amber-200 font-bold'
                      : 'bg-slate-900/80 border border-slate-800 text-slate-400 hover:text-slate-200'
                  }`}
                >
                  {s.date}
                </button>
              );
            })}
          </div>
        )}

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-4">
          {loading ? (
            <div className="py-12 text-center text-xs text-slate-400">正在加载历史结算数据...</div>
          ) : !activeSeason ? (
            <div className="py-12 text-center space-y-2">
              <Crown className="w-8 h-8 text-amber-400/50 mx-auto" />
              <div className="text-sm font-semibold text-slate-200">暂无历史结算记录</div>
              <div className="text-xs text-slate-400">
                每日北京时间 24:00 将自动归档完整战场快照并生成当日 Top 10 历史榜
              </div>
            </div>
          ) : (
            <div className="space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-slate-400 px-1">
                <div className="flex items-center gap-2">
                  <div className="inline-flex items-center rounded-xl bg-slate-900 border border-slate-700/80 p-0.5 text-xs font-bold">
                    <button
                      type="button"
                      onClick={() => setBoardMode('energy')}
                      className={`px-2.5 py-1 rounded-lg flex items-center gap-1 transition cursor-pointer ${
                        boardMode === 'energy'
                          ? 'bg-cyan-500/25 text-cyan-200'
                          : 'text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      <Crown className="w-3.5 h-3.5" /> 能量榜
                    </button>
                    <button
                      type="button"
                      onClick={() => setBoardMode('kills')}
                      className={`px-2.5 py-1 rounded-lg flex items-center gap-1 transition cursor-pointer ${
                        boardMode === 'kills'
                          ? 'bg-rose-500/25 text-rose-200'
                          : 'text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      <Skull className="w-3.5 h-3.5" /> 1h击杀榜
                    </button>
                    <button
                      type="button"
                      onClick={() => setBoardMode('damage')}
                      className={`px-2.5 py-1 rounded-lg flex items-center gap-1 transition cursor-pointer ${
                        boardMode === 'damage'
                          ? 'bg-orange-500/25 text-orange-200'
                          : 'text-slate-400 hover:text-slate-200'
                      }`}
                    >
                      <Flame className="w-3.5 h-3.5" /> 1h伤害榜
                    </button>
                  </div>
                  <span>
                    参赛 <b className="text-amber-300">{activeSeason.player_count}</b> 台
                  </span>
                </div>
                <span className="font-mono">
                  归档时间：{new Date(activeSeason.settled_at * 1000).toLocaleString('zh-CN')}
                </span>
              </div>

              <div className="rounded-xl border border-slate-800/90 overflow-hidden bg-slate-900/40">
                <div className="grid grid-cols-[44px_1fr_82px_62px_64px] px-3 py-2 text-[10px] font-mono text-slate-400 border-b border-slate-800/80 bg-slate-900/80">
                  <span>名次</span>
                  <span>战机名称</span>
                  <span className="text-right">K / D / A</span>
                  <span className="text-right">耗时</span>
                  <span className="text-right">{boardMode === 'damage' ? '1h伤害' : boardMode === 'kills' ? '1h击杀' : '最终能量'}</span>
                </div>
                <div className="divide-y divide-slate-800/60">
                  {activeRows.map((entry, idx) => {
                    const rank = idx + 1;
                    const rankClass =
                      rank === 1
                        ? 'text-amber-300 font-extrabold'
                        : rank === 2
                          ? 'text-slate-200 font-bold'
                          : rank === 3
                            ? 'text-orange-300 font-bold'
                            : 'text-slate-500';
                    return (
                      <div
                        key={`${activeSeason.date}-${entry.id}-${rank}`}
                        className="grid grid-cols-[44px_1fr_82px_62px_64px] items-center px-3 py-2 text-xs hover:bg-slate-800/35 transition"
                      >
                        <span className={`font-mono ${rankClass}`}>#{rank}</span>
                        <div className="flex items-center gap-2 min-w-0 pr-2">
                          <span
                            className="w-2.5 h-2.5 rounded-full shrink-0"
                            style={{ backgroundColor: entry.color, boxShadow: `0 0 8px ${entry.color}` }}
                          />
                          <span className="font-semibold text-slate-100 truncate">{entry.name}</span>
                          {(entry.streak ?? 0) >= 3 && (
                            <span className="inline-flex items-center gap-0.5 px-1 py-0.2 rounded bg-amber-500/20 text-amber-300 text-[10px] font-mono shrink-0">
                              <Flame className="w-2.5 h-2.5" />
                              {entry.streak}
                            </span>
                          )}
                        </div>
                        <span className="text-right font-mono text-[11px]">
                          <span className="text-emerald-300">{entry.kills}</span>/
                          <span className="text-rose-300">{entry.deaths}</span>/
                          <span className="text-sky-300">{entry.assists}</span>
                        </span>
                        <span className="text-right font-mono text-[11px] text-slate-400">
                          {Math.round(entry.avg_us)}µs
                        </span>
                        <span className={`text-right font-mono font-bold ${boardMode === 'damage' ? 'text-orange-300' : boardMode === 'kills' ? 'text-emerald-300' : 'text-cyan-300'}`}>
                          {boardMode === 'damage' ? Math.round(entry.damage_1h ?? 0) : boardMode === 'kills' ? entry.kills : Math.round(entry.energy)}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
