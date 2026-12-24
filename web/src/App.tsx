import { useEffect, useMemo, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronUp,
  Crown,
  Map as MapIcon,
  Crosshair,
  Hash,
  History,
  Plus,
  Radio,
  Skull,
  Clock,
  Sparkles,
  Trophy,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { ArenaAudio } from './audio';
import { BotDrawer } from './components/BotDrawer';
import { ChangelogModal, LATEST_CHANGELOG_VERSION } from './components/ChangelogModal';
import { HistoryLeaderboardModal } from './components/HistoryLeaderboardModal';
import { Minimap } from './components/Minimap';
import { ArenaRenderer, MinimapPulse } from './renderer';
import { WireV4Decoder } from './wire_v4';
import { CameraState, KillFeedItem, SavedBotCreds, WorldSnapshot } from './types';

const STORAGE_KEY = 'ai_arena_saved_bots_v1';
const OWNER_KEY_STORAGE = 'ai_arena_owner_key_v1';
const SEEN_CHANGELOG_KEY = 'ai_arena_seen_changelog';
const ENERGY_POPUP_KEY = 'ai_arena_energy_popups_v1';

function loadSavedBots(): SavedBotCreds[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function getOrCreateOwnerKey(): string {
  const existing = localStorage.getItem(OWNER_KEY_STORAGE);
  if (existing && existing.length >= 8) return existing;
  const generated =
    typeof crypto !== 'undefined' && 'randomUUID' in crypto
      ? `owner-${crypto.randomUUID().replace(/-/g, '').slice(0, 16)}`
      : `owner-${Math.random().toString(36).slice(2, 14)}${Date.now().toString(36)}`;
  localStorage.setItem(OWNER_KEY_STORAGE, generated);
  return generated;
}

function formatUs(us: number): string {
  if (!Number.isFinite(us) || us <= 0) return '<1μs';
  if (us < 10) return `${us.toFixed(1)}μs`;
  if (us < 1000) return `${Math.round(us)}μs`;
  return `${(us / 1000).toFixed(2)}ms`;
}

function usColorClass(us: number): string {
  if (us < 100) return 'text-emerald-300/90';
  if (us < 500) return 'text-amber-300/90';
  return 'text-rose-300/90';
}

export function App() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const rendererRef = useRef<ArenaRenderer | null>(null);
  const audioRef = useRef<ArenaAudio>(new ArenaAudio());

  const [ownerKey] = useState<string>(getOrCreateOwnerKey);
  const [snapshot, setSnapshot] = useState<WorldSnapshot | null>(null);
  const [connected, setConnected] = useState(false);
  const [bwKbs, setBwKbs] = useState<number>(0);
  const isCompactScreen = () =>
    typeof window !== 'undefined' && (window.innerWidth < 768 || window.innerHeight < 560);
  const [compactUi, setCompactUi] = useState<boolean>(isCompactScreen);
  const [leaderboardOpen, setLeaderboardOpen] = useState<boolean>(() => !isCompactScreen());
  const [leaderboardMode, setLeaderboardMode] = useState<'energy' | 'kills' | 'damage'>('energy');
  const [minimapOpen, setMinimapOpen] = useState<boolean>(() => !isCompactScreen());

  useEffect(() => {
    const onResize = () => {
      const compact = isCompactScreen();
      setCompactUi((prev) => {
        if (prev !== compact) {
          setLeaderboardOpen(!compact);
          setMinimapOpen(!compact);
        }
        return compact;
      });
    };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);
  const [followBotId, setFollowBotId] = useState<string | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [changelogOpen, setChangelogOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [resetCountdown, setResetCountdown] = useState<string>(() => {
    const nowSec = Math.floor(Date.now() / 1000);
    const cstSec = (nowSec + 8 * 3600) % 86400;
    const rem = 86400 - cstSec;
    const h = Math.floor(rem / 3600);
    const m = Math.floor((rem % 3600) / 60);
    const s = rem % 60;
    return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  });

  useEffect(() => {
    const timer = window.setInterval(() => {
      const nowSec = Math.floor(Date.now() / 1000);
      const cstSec = (nowSec + 8 * 3600) % 86400;
      const rem = 86400 - cstSec;
      const h = Math.floor(rem / 3600);
      const m = Math.floor((rem % 3600) / 60);
      const s = rem % 60;
      setResetCountdown(
        `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`,
      );
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);
  const [hasUnreadChangelog, setHasUnreadChangelog] = useState(
    () => localStorage.getItem(SEEN_CHANGELOG_KEY) !== LATEST_CHANGELOG_VERSION,
  );
  const [muted, setMuted] = useState(false);
  const [showEnergyPopups, setShowEnergyPopups] = useState<boolean>(
    () => localStorage.getItem(ENERGY_POPUP_KEY) !== '0',
  );
  const [savedBots, setSavedBots] = useState<SavedBotCreds[]>(loadSavedBots);
  const [killFeed, setKillFeed] = useState<KillFeedItem[]>([]);
  const [camera, setCamera] = useState<CameraState>({ x: 3200, y: 3200, zoom: 0.72 });
  const [pulses, setPulses] = useState<MinimapPulse[]>([]);

  const myBotIds = useMemo(() => new Set(savedBots.map((b) => b.id)), [savedBots]);
  const hasAutoFocused = useRef(false);
  const seenBuildId = useRef<string | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const lastViewportSentRef = useRef<{ t: number; rect: [number, number, number, number] }>({
    t: 0,
    rect: [0, 0, 0, 0],
  });

  useEffect(() => {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(savedBots));
    rendererRef.current?.setMyBotIds(savedBots.map((b) => b.id));
  }, [savedBots]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    let lastCamSync = 0;

    const renderer = new ArenaRenderer(canvas, audioRef.current, {
      onCameraUpdate: (cam, activePulses) => {
        const now = performance.now();
        if (now - lastCamSync > 66) {
          lastCamSync = now;
          setCamera(cam);
          setPulses(activePulses);
        }
        const sock = wsRef.current;
        if (sock && sock.readyState === WebSocket.OPEN) {
          const last = lastViewportSentRef.current;
          if (now - last.t >= 150) {
            const zoom = Math.max(0.12, cam.zoom);
            const halfW = (window.innerWidth * 0.5) / zoom + 140;
            const halfH = (window.innerHeight * 0.5) / zoom + 140;
            const rect: [number, number, number, number] = [
              Math.max(0, Math.round(cam.x - halfW)),
              Math.max(0, Math.round(cam.y - halfH)),
              Math.min(6400, Math.round(cam.x + halfW)),
              Math.min(6400, Math.round(cam.y + halfH)),
            ];
            const prev = last.rect;
            const moved =
              Math.abs(rect[0] - prev[0]) > 100 ||
              Math.abs(rect[1] - prev[1]) > 100 ||
              Math.abs(rect[2] - prev[2]) > 100 ||
              Math.abs(rect[3] - prev[3]) > 100;
            if (moved || last.t === 0) {
              lastViewportSentRef.current = { t: now, rect };
              sock.send(JSON.stringify({ v: rect }));
            }
          }
        }
      },
      onFollowBroken: () => setFollowBotId(null),
      onBotClicked: (id) => setFollowBotId(id),
    });
    renderer.setMyBotIds(savedBots.map((b) => b.id));
    rendererRef.current = renderer;

    const handleKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setChangelogOpen(false);
        setHistoryOpen(false);
        setFollowBotId(null);
        renderer.setFollowBot(null);
      }
    };
    window.addEventListener('keydown', handleKey);

    return () => {
      window.removeEventListener('keydown', handleKey);
      renderer.destroy();
      rendererRef.current = null;
    };
  }, []);

  useEffect(() => {
    let ws: WebSocket | null = null;
    let reconnectTimer = 0;
    let disposed = false;

    const decoder = new WireV4Decoder();
    let decodeChain = Promise.resolve();
    let lastUiSync = 0;
    let bwBytes = 0;
    let bwWindowStart = performance.now();

    const handleSnapshot = (data: WorldSnapshot) => {
      if (disposed) return;
      if (data.build_id) {
        if (seenBuildId.current && seenBuildId.current !== data.build_id) {
          window.location.reload();
          return;
        }
        seenBuildId.current = data.build_id;
      }
      rendererRef.current?.pushSnapshot(data);
      const nowPerf = performance.now();
      if (lastUiSync === 0 || nowPerf - lastUiSync >= 200) {
        lastUiSync = nowPerf;
        setSnapshot(data);
      }
    };

    const connect = () => {
      if (disposed) return;
      decoder.reset();
      const proto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
      ws = new WebSocket(`${proto}//${window.location.host}/ws?v=4`);
      ws.binaryType = 'arraybuffer';
      wsRef.current = ws;
      ws.onopen = () => {
        setConnected(true);
        lastViewportSentRef.current.t = 0;
      };
      ws.onclose = () => {
        if (wsRef.current === ws) wsRef.current = null;
        setConnected(false);
        setBwKbs(0);
        if (!disposed) {
          reconnectTimer = window.setTimeout(connect, 1500);
        }
      };
      ws.onmessage = (msg) => {
        const processFrame = (data: WorldSnapshot) => {
          handleSnapshot(data);
          if (disposed) return;

        if (!hasAutoFocused.current && data.leaderboard.length > 0) {
          hasAutoFocused.current = true;
          const leaderId = data.leaderboard[0].id;
          setFollowBotId(leaderId);
          rendererRef.current?.setFollowBot(leaderId);
        }

        const feedEvents = data.events.filter(
          (e) => e.kind === 'kill' || e.kind === 'airdrop_broken',
        );
        if (feedEvents.length > 0) {
          const now = Date.now();
          setKillFeed((prev) => {
            const added: KillFeedItem[] = feedEvents.map((e, i) =>
              e.kind === 'kill'
                ? {
                    id: `${data.t}-${i}-${now}`,
                    killerName: e.killer_name,
                    victimName: e.victim_name,
                    killerColor: e.killer_color,
                    victimColor: e.victim_color,
                    bounty: Math.round(e.bounty),
                    assistCount: e.assist_count,
                    killerStreak: e.killer_streak,
                    victimStreak: e.victim_streak,
                    createdAt: now,
                  }
                : {
                    id: `${data.t}-ad-${i}-${now}`,
                    killerName: e.breaker_name,
                    victimName: '星核空投宝箱',
                    killerColor: e.breaker_color,
                    victimColor: '#fde047',
                    bounty: Math.round(e.bounty),
                    assistCount: 0,
                    createdAt: now,
                  },
            );
            return [...added, ...prev].slice(0, 4);
          });
        }
        };

        const byteLen =
          msg.data instanceof ArrayBuffer
            ? msg.data.byteLength
            : typeof msg.data === 'string'
              ? msg.data.length
              : 0;
        bwBytes += byteLen;
        const bwNow = performance.now();
        if (bwNow - bwWindowStart >= 1000) {
          const kbs = (bwBytes / 1024) / ((bwNow - bwWindowStart) / 1000);
          setBwKbs(kbs);
          bwBytes = 0;
          bwWindowStart = bwNow;
        }

        if (msg.data instanceof ArrayBuffer) {
          const buf = msg.data;
          decodeChain = decodeChain
            .then(() => decoder.decodeBinary(buf))
            .then(processFrame)
            .catch(() => {});
        } else if (typeof msg.data === 'string') {
          processFrame(JSON.parse(msg.data) as WorldSnapshot);
        }
      };
    };

    connect();
    const feedCleaner = window.setInterval(() => {
      const cutoff = Date.now() - 4500;
      setKillFeed((prev) => prev.filter((item) => item.createdAt > cutoff));
    }, 1000);

    return () => {
      disposed = true;
      window.clearTimeout(reconnectTimer);
      window.clearInterval(feedCleaner);
      ws?.close();
    };
  }, []);

  const focusBot = (id: string | null) => {
    audioRef.current.unlock();
    setFollowBotId(id);
    rendererRef.current?.setFollowBot(id);
  };

  const openChangelog = () => {
    setChangelogOpen(true);
    setHasUnreadChangelog(false);
    localStorage.setItem(SEEN_CHANGELOG_KEY, LATEST_CHANGELOG_VERSION);
  };

  useEffect(() => {
    rendererRef.current?.setShowEnergyPopups(showEnergyPopups);
  }, [showEnergyPopups]);

  const toggleEnergyPopups = () => {
    setShowEnergyPopups((prev) => {
      const next = !prev;
      localStorage.setItem(ENERGY_POPUP_KEY, next ? '1' : '0');
      rendererRef.current?.setShowEnergyPopups(next);
      return next;
    });
  };

  const toggleMute = () => {
    audioRef.current.unlock();
    const next = !muted;
    setMuted(next);
    audioRef.current.setMuted(next);
  };

  const followedBot = useMemo(
    () => snapshot?.bots.find((b) => b.id === followBotId) ?? null,
    [snapshot, followBotId],
  );

  const rankedBots = useMemo(() => {
    if (!snapshot) return [];
    const source = snapshot.bots.length > 0 ? snapshot.bots : snapshot.leaderboard;
    return [...source].sort((a, b) => {
      if (leaderboardMode === 'damage') {
        const ad = a.damage_1h ?? 0;
        const bd = b.damage_1h ?? 0;
        return bd - ad || (b.kills_1h ?? b.kills) - (a.kills_1h ?? a.kills) || b.energy - a.energy;
      }
      if (leaderboardMode === 'kills') {
        const ak = a.kills_1h ?? a.kills;
        const bk = b.kills_1h ?? b.kills;
        const aa = a.assists_1h ?? a.assists;
        const ba = b.assists_1h ?? b.assists;
        return bk - ak || b.energy - a.energy || ba - aa;
      }
      return b.energy - a.energy || b.kills - a.kills;
    });
  }, [snapshot, leaderboardMode]);

  const topTenBots = useMemo(() => rankedBots.slice(0, 10), [rankedBots]);
  const myExtraRankedBots = useMemo(
    () =>
      rankedBots
        .slice(10)
        .map((entry, idx) => ({ entry, rank: idx + 11 }))
        .filter(({ entry }) => myBotIds.has(entry.id)),
    [rankedBots, myBotIds],
  );

  const leaderId = rankedBots[0]?.id ?? null;

  const renderLeaderboardRow = (entry: (typeof rankedBots)[number], rank: number) => {
    const isFollowed = followBotId === entry.id;
    const isMine = myBotIds.has(entry.id);
    const rankBadge = isMine
      ? 'text-amber-300 font-black'
      : rank === 1
        ? 'text-amber-300 font-black'
        : rank === 2
          ? 'text-slate-200 font-bold'
          : rank === 3
            ? 'text-orange-300 font-bold'
            : 'text-slate-500 font-semibold';

    const rowStyle = isMine
      ? isFollowed
        ? 'bg-gradient-to-r from-amber-500/30 via-amber-400/15 to-cyan-500/10 border-amber-300/80 shadow-[inset_3px_0_0_#fbbf24,0_0_14px_rgba(251,191,36,0.2)]'
        : 'bg-gradient-to-r from-amber-500/20 via-amber-400/10 to-transparent border-amber-400/45 shadow-[inset_3px_0_0_#fbbf24] hover:from-amber-500/28'
      : isFollowed
        ? 'bg-cyan-500/20 border-cyan-400/50'
        : 'hover:bg-slate-800/70 border-transparent';

    return (
      <button
        key={entry.id}
        onClick={() => focusBot(entry.id)}
        className={`w-full flex items-center gap-2 px-2 py-1.5 rounded-xl text-left transition cursor-pointer border ${rowStyle}`}
      >
        <span className={`w-6 text-[11px] font-mono ${rankBadge}`}>#{rank}</span>
        <span
          className="w-2.5 h-2.5 rounded-full shrink-0"
          style={{ backgroundColor: entry.color, boxShadow: `0 0 8px ${entry.color}` }}
        />
        <span
          className={`flex-1 text-xs truncate ${
            isMine ? 'font-bold text-amber-100' : 'font-semibold text-slate-100'
          }`}
        >
          {entry.name}
          {(entry.streak ?? 0) >= 3 && (
            <span
              className={`ml-1 px-1 py-0.2 rounded font-mono text-[9px] font-bold ${
                (entry.streak ?? 0) >= 10
                  ? 'bg-amber-400/25 text-amber-200 border border-amber-300/60'
                  : (entry.streak ?? 0) >= 6
                    ? 'bg-orange-500/25 text-orange-200 border border-orange-400/50'
                    : 'bg-rose-500/20 text-rose-200 border border-rose-400/40'
              }`}
              title={`当前单命连杀 ${entry.streak} 人`}
            >
              🔥{entry.streak}
            </span>
          )}
          {isMine && (
            <span className="ml-1.5 px-1.5 py-0.2 rounded bg-amber-400 text-slate-950 font-extrabold text-[9px]">
              我
            </span>
          )}
        </span>
        <span
          className="w-14 text-right text-[11px] font-mono text-slate-300"
          title={leaderboardMode === 'energy' ? '累计 K / D / A' : '最近 1 小时 K / D / A'}
        >
          <span className="text-emerald-300">
            {leaderboardMode === 'energy' ? entry.kills : (entry.kills_1h ?? entry.kills)}
          </span>
          <span className="text-slate-600">/</span>
          <span className="text-rose-300">
            {leaderboardMode === 'energy' ? entry.deaths : (entry.deaths_1h ?? entry.deaths)}
          </span>
          <span className="text-slate-600">/</span>
          <span className="text-sky-300">
            {leaderboardMode === 'energy' ? entry.assists : (entry.assists_1h ?? entry.assists)}
          </span>
        </span>
        <span
          className={`w-12 text-right text-[10px] font-mono ${usColorClass(entry.avg_us)}`}
          title="单帧决策平均耗时（微秒）"
        >
          {formatUs(entry.avg_us)}
        </span>
        <span
          className={`w-10 text-right text-xs font-mono font-bold ${
            isMine
              ? 'text-amber-300'
              : leaderboardMode === 'damage'
                ? 'text-orange-300'
                : leaderboardMode === 'kills'
                  ? 'text-emerald-300'
                  : 'text-cyan-300'
          }`}
        >
          {leaderboardMode === 'damage'
            ? (entry.damage_1h ?? 0) >= 10000
              ? `${((entry.damage_1h ?? 0) / 1000).toFixed(1)}k`
              : Math.round(entry.damage_1h ?? 0)
            : leaderboardMode === 'kills'
              ? (entry.kills_1h ?? entry.kills)
              : Math.round(entry.energy)}
        </span>
      </button>
    );
  };

  return (
    <div className="relative w-full h-full overflow-hidden bg-[#040714]">
      <canvas ref={canvasRef} className="block w-full h-full cursor-grab active:cursor-grabbing touch-none select-none" />

      {/* Top-Left: Brand Status + Collapsible Live KDA Leaderboard */}
      <div className="fixed top-2 left-2 md:top-4 md:left-4 z-20 flex flex-col gap-1.5 md:gap-2.5 w-[calc(100vw-1rem)] md:w-[388px] max-w-[420px]">
        <div className="inline-flex items-center justify-between gap-2 px-3 py-1.5 md:px-3.5 md:py-2.5 rounded-xl md:rounded-2xl bg-slate-950/82 backdrop-blur-md border border-sky-400/25 shadow-[0_0_25px_rgba(0,240,255,0.14)]">
          <div className="flex items-center gap-1.5 md:gap-2 shrink-0">
            <Sparkles className="w-3.5 h-3.5 md:w-4 md:h-4 text-cyan-400 shrink-0" />
            <span className="font-extrabold tracking-wider text-xs md:text-sm whitespace-nowrap bg-gradient-to-r from-cyan-300 via-sky-200 to-fuchsia-300 bg-clip-text text-transparent">
              AI ARENA
            </span>
          </div>
          <div className="flex items-center gap-1.5 text-[11px] text-slate-300 whitespace-nowrap">
            <span className="flex items-center gap-1">
              <Radio className={`w-3 h-3 shrink-0 ${connected ? 'text-emerald-400 animate-pulse' : 'text-rose-400'}`} />
              <span className="hidden sm:inline">{connected ? '24H 激战' : '重连中'}</span>
            </span>
            {snapshot && (
              <>
                <span className="text-slate-400">
                  <span className="hidden sm:inline">· </span>玩家 <b className="text-amber-300">{snapshot.player_count}</b>
                </span>
                {typeof snapshot.viewer_count === 'number' && (
                  <span className="text-slate-400" title="当前在线客户端数量">
                    · 在线 <b className="text-cyan-300">{snapshot.viewer_count}</b>
                  </span>
                )}
                {connected && (
                  <span className="text-slate-400 font-mono" title="实时 WebSocket 下行带宽">
                    · <b className="text-emerald-300">{bwKbs.toFixed(1)}</b>KB/s
                  </span>
                )}
              </>
            )}
          </div>
        </div>

        <div className="rounded-xl md:rounded-2xl bg-slate-950/78 backdrop-blur-md border border-sky-400/25 shadow-[0_0_30px_rgba(0,240,255,0.12)] overflow-hidden">
          <div
            role="button"
            tabIndex={0}
            onClick={() => setLeaderboardOpen((v) => !v)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                setLeaderboardOpen((v) => !v);
              }
            }}
            className="w-full flex items-center justify-between px-3 py-1.5 md:px-3.5 md:py-2 border-b border-slate-800/80 hover:bg-slate-900/50 transition cursor-pointer select-none"
          >
            <div className="flex items-center gap-1.5 min-w-0">
              {leaderboardMode === 'kills' ? (
                <Skull className="w-3.5 h-3.5 md:w-4 md:h-4 text-rose-400 shrink-0" />
              ) : (
                <Crown className="w-3.5 h-3.5 md:w-4 md:h-4 text-amber-300 shrink-0" />
              )}
              <div
                className="inline-flex items-center rounded-lg bg-slate-900/90 border border-slate-700/80 p-0.5 text-[10px] font-bold shrink-0"
                onClick={(e) => e.stopPropagation()}
              >
                <button
                  type="button"
                  onClick={() => setLeaderboardMode('energy')}
                  className={`px-1.5 py-0.5 rounded-md transition cursor-pointer ${
                    leaderboardMode === 'energy'
                      ? 'bg-cyan-500/25 text-cyan-200'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  能量
                </button>
                <button
                  type="button"
                  onClick={() => setLeaderboardMode('kills')}
                  className={`px-1.5 py-0.5 rounded-md transition cursor-pointer ${
                    leaderboardMode === 'kills'
                      ? 'bg-rose-500/25 text-rose-200'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  1h杀
                </button>
                <button
                  type="button"
                  onClick={() => setLeaderboardMode('damage')}
                  className={`px-1.5 py-0.5 rounded-md transition cursor-pointer ${
                    leaderboardMode === 'damage'
                      ? 'bg-orange-500/25 text-orange-200'
                      : 'text-slate-400 hover:text-slate-200'
                  }`}
                >
                  1h伤
                </button>
              </div>
              {!leaderboardOpen && topTenBots[0] && (
                <span className="text-[11px] text-slate-300 truncate ml-1">
                  #1 <b className={leaderboardMode === 'kills' ? 'text-emerald-300' : 'text-cyan-300'}>{topTenBots[0].name}</b> (
                  {leaderboardMode === 'damage' ? `${Math.round(topTenBots[0].damage_1h ?? 0)}伤/1h` : leaderboardMode === 'kills' ? `${topTenBots[0].kills_1h ?? topTenBots[0].kills}杀/1h` : Math.round(topTenBots[0].energy)})
                </span>
              )}
            </div>
            <div className="flex items-center gap-2 text-[10px] font-mono text-slate-400 shrink-0">
              {leaderboardOpen && (
                <>
                  <span className="w-14 text-right">K/D/A</span>
                  <span className="w-12 text-right">耗时</span>
                  <span className="w-10 text-right">{leaderboardMode === 'damage' ? '1h伤' : leaderboardMode === 'kills' ? '1h杀' : '能量'}</span>
                </>
              )}
              {leaderboardOpen ? (
                <ChevronUp className="w-3.5 h-3.5 text-slate-400" />
              ) : (
                <ChevronDown className="w-3.5 h-3.5 text-slate-400" />
              )}
            </div>
          </div>
          {leaderboardOpen && (
            <div className="p-1.5 space-y-0.5 max-h-[42vh] md:max-h-none overflow-y-auto">
              {topTenBots.map((entry, idx) => renderLeaderboardRow(entry, idx + 1))}
              {myExtraRankedBots.length > 0 && (
                <>
                  <div className="flex items-center gap-2 px-2 py-1 text-[10px] text-amber-300/75 select-none">
                    <span className="flex-1 border-t border-dashed border-amber-400/35" />
                    <span>我的排名</span>
                    <span className="flex-1 border-t border-dashed border-amber-400/35" />
                  </div>
                  {myExtraRankedBots.map(({ entry, rank }) => renderLeaderboardRow(entry, rank))}
                </>
              )}
            </div>
          )}
          <div className="px-3 py-1.5 border-t border-slate-800/80 bg-slate-900/55 flex items-center justify-between gap-2 text-[10px]">
            <span className="text-slate-400 flex items-center gap-1 whitespace-nowrap">
              <Clock className="w-3 h-3 text-amber-300/80 shrink-0" />
              每日 24:00(京) 重置 · <b className="font-mono text-amber-200">{resetCountdown}</b>
            </span>
            <button
              type="button"
              onClick={() => setHistoryOpen(true)}
              className="text-amber-300 hover:text-amber-200 font-semibold flex items-center gap-1 whitespace-nowrap cursor-pointer"
            >
              <Trophy className="w-3 h-3" /> 近7天榜
            </button>
          </div>
        </div>
      </div>

      {/* Top-Center Active Airdrop Alert Banner */}
      {snapshot?.airdrop && (
        <button
          onClick={() => {
            audioRef.current.unlock();
            rendererRef.current?.focusWorldPoint(snapshot.airdrop!.x, snapshot.airdrop!.y);
          }}
          className={`fixed ${
            compactUi ? 'top-[86px]' : 'top-4'
          } left-1/2 -translate-x-1/2 z-20 max-w-[calc(100vw-1rem)] px-3 py-1.5 md:px-4 md:py-2 rounded-full bg-amber-500/20 hover:bg-amber-500/30 backdrop-blur-md border border-amber-300/60 shadow-[0_0_24px_rgba(250,204,21,0.35)] text-[11px] md:text-xs font-bold text-amber-200 flex items-center gap-1.5 md:gap-2 whitespace-nowrap truncate transition cursor-pointer`}
        >
          <span className="w-2 h-2 rounded-full bg-amber-300 animate-ping shrink-0" />
          <span className="truncate">
            {snapshot.airdrop.state === 1
              ? `星核空投 · ${snapshot.airdrop.timer.toFixed(1)}s 后降落（点击直飞）`
              : `星核宝箱已落地 · 耐久 ${Math.ceil(snapshot.airdrop.hp)}（点击围观）`}
          </span>
        </button>
      )}

      {/* Top-Right: Live Kill Feed (positioned below header on mobile, top-right on desktop) */}
      {!drawerOpen && killFeed.length > 0 && !(compactUi && leaderboardOpen) && (
        <div
          className={`fixed ${
            compactUi
              ? snapshot?.airdrop
                ? 'top-[122px] right-2'
                : 'top-[86px] right-2'
              : 'top-4 right-4'
          } z-20 flex flex-col items-end gap-1 md:gap-1.5 pointer-events-none max-w-[calc(100vw-1rem)] md:max-w-sm`}
        >
          {(compactUi ? killFeed.slice(0, 2) : killFeed).map((item) => (
            <div
              key={item.id}
              className="px-2.5 py-1 md:px-3 md:py-1.5 rounded-lg md:rounded-xl bg-slate-950/76 backdrop-blur-md border border-slate-800/90 text-[11px] md:text-xs flex items-center gap-1 md:gap-1.5 shadow-lg max-w-full"
            >
              <Skull className="w-3 h-3 md:w-3.5 md:h-3.5 text-rose-400 shrink-0" />
              <span className="font-semibold truncate max-w-[78px] md:max-w-[96px]" style={{ color: item.killerColor }}>
                {item.killerName}
              </span>
              {item.assistCount > 0 && (
                <span className="text-[10px] text-sky-300/90 font-mono shrink-0">+{item.assistCount}助</span>
              )}
              <span className="text-slate-500 shrink-0">击碎</span>
              <span className="font-semibold truncate max-w-[78px] md:max-w-[96px]" style={{ color: item.victimColor }}>
                {item.victimName}
              </span>
              {(item.victimStreak ?? 0) >= 3 && (
                <span className="hidden sm:inline px-1.5 py-0.2 rounded bg-amber-400/20 border border-amber-300/50 text-amber-200 text-[10px] font-bold shrink-0">
                  终结{item.victimStreak}连杀
                </span>
              )}
              <span className="font-mono text-[10px] md:text-[11px] text-amber-300 ml-0.5 shrink-0">+{item.bounty}</span>
            </div>
          ))}
        </div>
      )}

      {/* Bottom-Right Radar Minimap (collapsible on mobile so it never covers bottom HUD) */}
      {!drawerOpen && minimapOpen && (
        <div className="fixed bottom-[108px] right-2 md:bottom-4 md:right-4 z-20">
          <Minimap
            snapshot={snapshot}
            camera={camera}
            pulses={pulses}
            myBotIds={myBotIds}
            onJump={(x, y) => {
              audioRef.current.unlock();
              rendererRef.current?.focusWorldPoint(x, y);
            }}
          />
        </div>
      )}

      {/* Bottom Center Spectate HUD + Main Deploy CTA */}
      <div className="fixed bottom-2 md:bottom-4 left-1/2 -translate-x-1/2 z-20 flex flex-col items-center gap-1.5 md:gap-2.5 max-w-[calc(100vw-1rem)]">
        {followedBot && (
          <div className="px-3 py-1 md:px-4 md:py-1.5 rounded-full bg-slate-950/86 backdrop-blur-md border border-cyan-400/35 text-[11px] md:text-xs flex items-center gap-2 md:gap-3 shadow-lg whitespace-nowrap max-w-full overflow-x-auto">
            <span className="flex items-center gap-1.5 font-semibold text-white shrink-0">
              <span
                className="w-2 h-2 md:w-2.5 md:h-2.5 rounded-full shrink-0"
                style={{ backgroundColor: followedBot.color, boxShadow: `0 0 8px ${followedBot.color}` }}
              />
              <span className="truncate max-w-[84px] md:max-w-[140px]">{followedBot.name}</span>
            </span>
            <span className="text-cyan-300 font-mono font-bold shrink-0">
              <span className="hidden sm:inline">能量 </span>
              {Math.round(followedBot.energy)}
            </span>
            <span className="font-mono text-slate-300 shrink-0">
              <span className="hidden sm:inline">KDA </span>
              <b className="text-emerald-300">{followedBot.kills}</b>/
              <b className="text-rose-300">{followedBot.deaths}</b>/
              <b className="text-sky-300">{followedBot.assists}</b>
            </span>
            <span className={`hidden sm:inline font-mono shrink-0 ${usColorClass(followedBot.avg_us)}`}>
              {formatUs(followedBot.avg_us)}
            </span>
            <span className="hidden md:inline text-slate-400 font-mono shrink-0">
              存活 {Math.floor(followedBot.alive_sec)}s
            </span>
            <button
              onClick={() => focusBot(null)}
              className="text-slate-400 hover:text-white underline text-[11px] cursor-pointer shrink-0"
            >
              自由视角
            </button>
          </div>
        )}

        <div className="flex items-center gap-1.5 md:gap-2 px-2 py-1.5 md:px-3 md:py-2 rounded-2xl bg-slate-950/84 backdrop-blur-xl border border-sky-400/25 shadow-[0_0_35px_rgba(0,240,255,0.16)] whitespace-nowrap">
          <button
            onClick={() => leaderId && focusBot(leaderId)}
            className="px-2.5 py-1.5 md:px-3 md:py-2 rounded-xl text-[11px] md:text-xs font-semibold text-amber-200 bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/30 flex items-center gap-1 md:gap-1.5 transition cursor-pointer shrink-0"
          >
            <Crown className="w-3.5 h-3.5 shrink-0" /> 追榜一
          </button>

          {savedBots.length > 0 && (
            <button
              onClick={() => focusBot(savedBots[0].id)}
              className="px-2.5 py-1.5 md:px-3 md:py-2 rounded-xl text-[11px] md:text-xs font-semibold text-sky-200 bg-sky-500/15 hover:bg-sky-500/25 border border-sky-400/30 flex items-center gap-1 md:gap-1.5 transition cursor-pointer shrink-0"
            >
              <Crosshair className="w-3.5 h-3.5 shrink-0" /> <span className="hidden sm:inline">找我的 AI</span><span className="sm:hidden">我的</span>
            </button>
          )}

          <button
            onClick={() => {
              audioRef.current.unlock();
              setDrawerOpen(true);
            }}
            className="px-3.5 py-1.5 md:px-5 md:py-2 rounded-xl text-[11px] md:text-xs font-extrabold text-slate-950 bg-gradient-to-r from-cyan-400 via-sky-300 to-teal-300 hover:from-cyan-300 hover:to-teal-200 shadow-[0_0_24px_rgba(34,211,238,0.45)] flex items-center gap-1 md:gap-1.5 transition cursor-pointer shrink-0"
          >
            <Plus className="w-3.5 h-3.5 md:w-4 md:h-4 shrink-0" />
            <span className="hidden sm:inline">
              {savedBots.length > 0 ? `管理 / 投放 AI (${savedBots.length}/2)` : '投放我的 AI'}
            </span>
            <span className="sm:hidden">
              {savedBots.length > 0 ? `管理 AI (${savedBots.length}/2)` : '投放 AI'}
            </span>
          </button>

          <button
            onClick={() => setMinimapOpen((v) => !v)}
            className={`md:hidden p-1.5 rounded-xl border transition cursor-pointer shrink-0 ${
              minimapOpen
                ? 'bg-cyan-500/20 border-cyan-400/50 text-cyan-300'
                : 'bg-slate-900/90 border-slate-700/80 text-slate-300'
            }`}
            title={minimapOpen ? '隐藏战场雷达' : '显示战场雷达'}
          >
            <MapIcon className="w-4 h-4" />
          </button>

          <button
            onClick={() => setHistoryOpen(true)}
            className="p-1.5 md:p-2 rounded-xl bg-slate-900/90 hover:bg-slate-800 border border-amber-400/30 text-amber-300 transition cursor-pointer shrink-0"
            title="查看近 7 天历史霸主榜"
          >
            <Trophy className="w-4 h-4" />
          </button>

          <button
            onClick={openChangelog}
            className="relative p-1.5 md:p-2 rounded-xl bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-slate-200 transition cursor-pointer shrink-0"
            title="查看战场更新日志"
          >
            <History className="w-4 h-4 text-sky-300" />
            {hasUnreadChangelog && (
              <span className="absolute top-1 right-1 w-2 h-2 rounded-full bg-amber-400 shadow-[0_0_8px_#fbbf24]" />
            )}
          </button>

          <button
            onClick={toggleEnergyPopups}
            className={`px-2 py-1.5 md:px-2.5 md:py-2 rounded-xl border text-[11px] font-semibold flex items-center gap-1 transition cursor-pointer shrink-0 ${
              showEnergyPopups
                ? 'bg-emerald-500/15 hover:bg-emerald-500/25 border-emerald-400/40 text-emerald-200'
                : 'bg-slate-900/90 hover:bg-slate-800 border-slate-700/80 text-slate-500'
            }`}
            title={showEnergyPopups ? '关闭能量增减跳字' : '开启能量增减跳字'}
          >
            <Hash className="w-3.5 h-3.5 shrink-0" />
            <span className="hidden sm:inline">跳字</span>
          </button>

          <button
            onClick={toggleMute}
            className="p-1.5 md:p-2 rounded-xl bg-slate-900/90 hover:bg-slate-800 border border-slate-700/80 text-slate-200 transition cursor-pointer shrink-0"
            title={muted ? '开启战场音效' : '静音'}
          >
            {muted ? <VolumeX className="w-4 h-4 text-slate-500" /> : <Volume2 className="w-4 h-4 text-cyan-300" />}
          </button>
        </div>
      </div>

      {/* Right Slide-Over AI Command Drawer */}
      <BotDrawer
        open={drawerOpen}
        ownerKey={ownerKey}
        savedBots={savedBots}
        onClose={() => setDrawerOpen(false)}
        onBotCreated={(creds, replacedId) => {
          setSavedBots((prev) => {
            const filtered = prev.filter((b) => b.id !== creds.id && b.id !== replacedId);
            return [creds, ...filtered].slice(0, 2);
          });
        }}
        onBotUpdated={(creds) => {
          setSavedBots((prev) => prev.map((b) => (b.id === creds.id ? creds : b)));
        }}
        onBotDeleted={(id) => {
          setSavedBots((prev) => prev.filter((b) => b.id !== id));
          if (followBotId === id) focusBot(null);
        }}
        onFocusBot={(id) => focusBot(id)}
      />

      <ChangelogModal open={changelogOpen} onClose={() => setChangelogOpen(false)} />
      <HistoryLeaderboardModal open={historyOpen} onClose={() => setHistoryOpen(false)} />
    </div>
  );
}
