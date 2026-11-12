/**
 * Playlists: named groups of tracks the user keeps for themselves.
 *
 * Entries are identities (artist + title), not files. That is the point: a playlist
 * can hold a track that was never saved, and if the same track later lands in the
 * library, playback picks the file automatically because the player looks it up by
 * the same identity.
 */
export type PlaylistTrack = {
  artist: string;
  title: string;
  artwork: string | null;
  duration: number;
  source: string;
};

export type Playlist = {
  id: string;
  name: string;
  tracks: PlaylistTrack[];
};

const LS = "sb.playlists";

/**
 * Backup files carry a small envelope, so a stray JSON file picked by mistake can
 * be told apart from one of ours. A bare array is still accepted on import: that
 * is what the list looked like before there was a backup button.
 */
export const BACKUP_KIND = "wagmify-playlists";
export const BACKUP_VERSION = 1;

export function keyOf(t: { artist: string; title: string }): string {
  return `${t.artist.toLowerCase()}\u0000${t.title.toLowerCase()}`;
}

export function readPlaylists(): Playlist[] {
  try {
    const raw = localStorage.getItem(LS);
    const parsed = raw ? JSON.parse(raw) : null;
    if (Array.isArray(parsed)) {
      return parsed.filter((p) => p && typeof p.name === "string" && Array.isArray(p.tracks));
    }
  } catch {
    /* a corrupt list should not take the app down */
  }
  return [];
}

export function writePlaylists(list: Playlist[]) {
  try {
    localStorage.setItem(LS, JSON.stringify(list));
  } catch {
    /* storage full: the session still works */
  }
}

export function newPlaylist(name: string): Playlist {
  return {
    id: `pl-${Date.now().toString(36)}`,
    name: name.trim() || "Untitled",
    tracks: [],
  };
}

/** The same track twice in one playlist is never useful. */
export function withTrack(list: Playlist[], id: string, track: PlaylistTrack): Playlist[] {
  return list.map((p) =>
    p.id === id && !p.tracks.some((t) => keyOf(t) === keyOf(track))
      ? { ...p, tracks: [...p.tracks, track] }
      : p,
  );
}

export function withoutTrack(list: Playlist[], id: string, track: { artist: string; title: string }): Playlist[] {
  return list.map((p) =>
    p.id === id ? { ...p, tracks: p.tracks.filter((t) => keyOf(t) !== keyOf(track)) } : p,
  );
}

export function renamePlaylist(list: Playlist[], id: string, name: string): Playlist[] {
  return list.map((p) => (p.id === id ? { ...p, name: name.trim() || p.name } : p));
}

/** The text written to the file the user picked. Indented: a backup people may open. */
export function playlistsBackup(list: Playlist[]): string {
  return JSON.stringify(
    {
      kind: BACKUP_KIND,
      version: BACKUP_VERSION,
      exportedAt: new Date().toISOString(),
      playlists: list,
    },
    null,
    2,
  );
}

/** A track from a file has no type, so every field is checked before it is trusted. */
function cleanTrack(raw: unknown): PlaylistTrack | null {
  if (!raw || typeof raw !== "object") return null;
  const t = raw as Record<string, unknown>;
  const artist = typeof t.artist === "string" ? t.artist : "";
  const title = typeof t.title === "string" ? t.title : "";
  if (!artist && !title) return null;
  return {
    artist,
    title,
    artwork: typeof t.artwork === "string" && t.artwork ? t.artwork : null,
    duration: typeof t.duration === "number" && Number.isFinite(t.duration) ? t.duration : 0,
    source: typeof t.source === "string" ? t.source : "",
  };
}

/**
 * Reads a backup into playlists, or throws a sentence the dialog can show. Accepts
 * our envelope and a plain `Playlist[]`, and drops anything that is not a list with
 * a name — a half-written file should import what it can, not nothing.
 */
export function parsePlaylistsBackup(text: string): Playlist[] {
  let raw: unknown;
  try {
    raw = JSON.parse(text);
  } catch {
    throw new Error("That file is not valid JSON.");
  }

  const list = Array.isArray(raw)
    ? raw
    : raw && typeof raw === "object"
      ? (raw as { playlists?: unknown }).playlists
      : null;
  if (!Array.isArray(list)) throw new Error("That file does not contain any playlists.");

  const out: Playlist[] = [];
  for (const item of list) {
    if (!item || typeof item !== "object") continue;
    const p = item as Record<string, unknown>;
    const name = typeof p.name === "string" ? p.name.trim() : "";
    if (!name) continue;
    const seen = new Set<string>();
    const tracks: PlaylistTrack[] = [];
    for (const rawTrack of Array.isArray(p.tracks) ? p.tracks : []) {
      const track = cleanTrack(rawTrack);
      if (!track || seen.has(keyOf(track))) continue;
      seen.add(keyOf(track));
      tracks.push(track);
    }
    out.push({
      id: typeof p.id === "string" && p.id ? p.id : `pl-${Date.now().toString(36)}-${out.length}`,
      name,
      tracks,
    });
  }

  if (!out.length) throw new Error("That file does not contain any playlists.");
  return out;
}

/**
 * Importing adds to what is already here. A list with the same name (ignoring case)
 * is extended with the tracks it does not have yet; everything else is appended, so
 * nothing the user already made can be destroyed by a stray import.
 */
export function mergePlaylists(current: Playlist[], incoming: Playlist[]): Playlist[] {
  const out = current.map((p) => ({ ...p, tracks: [...p.tracks] }));
  for (const src of incoming) {
    const existing = out.find((p) => p.name.toLowerCase() === src.name.toLowerCase());
    if (existing) {
      for (const track of src.tracks) {
        if (!existing.tracks.some((t) => keyOf(t) === keyOf(track))) existing.tracks.push(track);
      }
      continue;
    }
    const id = out.some((p) => p.id === src.id)
      ? `pl-${Date.now().toString(36)}-${out.length}`
      : src.id;
    out.push({ ...src, id, tracks: [...src.tracks] });
  }
  return out;
}
