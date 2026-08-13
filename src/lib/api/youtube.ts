import { invoke } from '@tauri-apps/api/core'
import type { DownloadMode, Track, YoutubeProbeResult, YoutubeVideoInfo } from '../types'

export const probeYoutubeUrl = (url: string) => invoke<YoutubeProbeResult>('probe_youtube_url', { url })

/** No hace nada si el análisis ya terminó — no hace falta chequear eso antes de llamarla. */
export const cancelYoutubeProbe = () => invoke<void>('cancel_youtube_probe')

/**
 * URL directa (googlevideo.com) del mejor audio de `url`, para "preoír" sin
 * descargar nada. Expira en unas horas — se resuelve de nuevo cada vez que
 * se le da play a la vista previa, nunca se cachea.
 */
export const getYoutubePreviewUrl = (url: string) => invoke<string>('get_youtube_preview_url', { url })

export const downloadYoutubeTrack = (
  video: YoutubeVideoInfo,
  sourceUrl: string,
  mode: DownloadMode,
  quality: string,
) =>
  invoke<Track>('download_youtube_track', {
    url: sourceUrl,
    videoId: video.video_id,
    title: video.title,
    uploader: video.uploader,
    thumbnailUrl: video.thumbnail_url,
    mode,
    quality,
  })

export const getYoutubeTracks = () => invoke<Track[]>('get_youtube_tracks')

/** Ruta efectiva actual (elegida en Ajustes, o la caché por defecto si no se configuró ninguna). */
export const getYoutubeDownloadDir = () => invoke<string>('get_youtube_download_dir')
export const deleteYoutubeTrack = (id: number) => invoke<void>('delete_youtube_track', { id })

/**
 * Vuelve a consultarle a yt-dlp si el video sigue disponible. Resuelve si
 * está disponible; rechaza con `ERR_YOUTUBE_VIDEO_UNAVAILABLE` si ya no
 * existe (privado/eliminado) — cualquier otro código de error NO significa
 * que el video haya desaparecido (podría ser falta de red, por ejemplo).
 */
export const checkYoutubeTrackAvailability = (id: number) =>
  invoke<void>('check_youtube_track_availability', { id })

export const getVideoTags = (videoId: string) => invoke<string[]>('get_video_tags', { videoId })
export const setVideoTags = (videoId: string, tags: string[]) =>
  invoke<void>('set_video_tags', { videoId, tags })
