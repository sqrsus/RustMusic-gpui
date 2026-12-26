# P5 core API 映射清单

由 `crates/rgmusic-core/src/api` 的公开函数自动生成。`UI 已接入` 表示 P5 GPUI 已有入口；`核心已映射` 表示命令存在、可继续在 P6/P7 补入口或低频保留。

| 模块 | 方法 | 状态 |
| --- | --- | --- |
| bilibili.rs | `bilibili_add` | UI 已接入 |
| bilibili.rs | `bilibili_qr_create` | 核心已映射 |
| bilibili.rs | `bilibili_qr_check` | 核心已映射 |
| bilibili.rs | `bilibili_status` | 核心已映射 |
| bilibili.rs | `bilibili_logout` | 核心已映射 |
| bilibili.rs | `bilibili_lyric` | UI 已接入 |
| bilibili.rs | `bilibili_search` | UI 已接入 |
| bilibili.rs | `bilibili_space` | 核心已映射 |
| bilibili.rs | `bilibili_space_more` | 核心已映射 |
| bilibili.rs | `bilibili_fav_folders` | 核心已映射 |
| bilibili.rs | `bilibili_fav_list` | 核心已映射 |
| bilibili.rs | `bilibili_space_collection` | 核心已映射 |
| bilibili.rs | `bilibili_space_collection_more` | 核心已映射 |
| bilibili.rs | `bilibili_video_info` | 核心已映射 |
| bilibili.rs | `bilibili_play` | UI 已接入 |
| cover.rs | `fetch_cover` | 核心已映射 |
| cover.rs | `extract_cover_palette` | 核心已映射 |
| desktop_lyrics.rs | `desktop_lyrics_open` | 核心已映射 |
| desktop_lyrics.rs | `desktop_lyrics_close` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_set_state` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_get_state` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_media_control` | 核心已映射 |
| desktop_lyrics.rs | `desktop_lyrics_unlock` | 核心已映射 |
| desktop_lyrics.rs | `desktop_lyrics_set_always_top` | 核心已映射 |
| desktop_lyrics.rs | `desktop_lyrics_is_open` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_menubar_line` | 核心已映射 |
| desktop_lyrics.rs | `menubar_extension_install` | 核心已映射 |
| desktop_lyrics.rs | `menubar_extension_install` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_taskbar_line` | 核心已映射 |
| desktop_lyrics.rs | `taskbar_lyrics_set_enabled` | 核心已映射 |
| desktop_lyrics.rs | `taskbar_lyrics_list_displays` | 核心已映射 |
| desktop_lyrics.rs | `taskbar_lyrics_set_display` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_taskbar_set_lines` | 核心已映射 |
| desktop_lyrics.rs | `dlyrics_taskbar_color` | 核心已映射 |
| download/mod.rs | `prepare_playlist_download_dir` | 核心已映射 |
| download/mod.rs | `cleanup_empty_download_subdir` | 核心已映射 |
| download/mod.rs | `like_online` | UI 已接入 |
| download/mod.rs | `download_online` | UI 已接入 |
| download/mod.rs | `liked_online_list` | UI 已接入 |
| download/mod.rs | `downloaded_online_list` | UI 已接入 |
| download/mod.rs | `recent_online_list` | UI 已接入 |
| download/mod.rs | `save_dir_get` | 核心已映射 |
| download/mod.rs | `save_dir_set` | 核心已映射 |
| kugou.rs | `kugou_search` | UI 已接入 |
| kugou.rs | `kugou_search_suggest` | 核心已映射 |
| kugou.rs | `kugou_search_typed` | 核心已映射 |
| kugou.rs | `kugou_singer_tracks` | 核心已映射 |
| kugou.rs | `kugou_album_tracks` | 核心已映射 |
| kugou.rs | `kugou_play` | UI 已接入 |
| kugou.rs | `kugou_lyric` | UI 已接入 |
| kugou.rs | `kugou_qr_create` | 核心已映射 |
| kugou.rs | `kugou_qr_check` | 核心已映射 |
| kugou.rs | `kugou_status` | 核心已映射 |
| kugou.rs | `kugou_logout` | 核心已映射 |
| kugou.rs | `kugou_toplists` | UI 已接入 |
| kugou.rs | `kugou_toplist_tracks` | UI 已接入 |
| kugou.rs | `kugou_random_playlist` | 核心已映射 |
| kugou.rs | `kugou_playlist_tracks` | 核心已映射 |
| kugou.rs | `kugou_user_playlists` | 核心已映射 |
| kugou.rs | `kugou_import_playlist` | 核心已映射 |
| library.rs | `list_tracks` | 核心已映射 |
| library.rs | `get_scan_state` | 核心已映射 |
| library.rs | `list_folders` | 核心已映射 |
| library.rs | `add_folder` | 核心已映射 |
| library.rs | `remove_folder` | 核心已映射 |
| library.rs | `rescan` | 核心已映射 |
| library.rs | `open_folder` | 核心已映射 |
| library.rs | `drop_paths` | 核心已映射 |
| library.rs | `like_track` | 核心已映射 |
| library.rs | `like_tracks` | 核心已映射 |
| library.rs | `delete_track` | 核心已映射 |
| library.rs | `delete_tracks` | 核心已映射 |
| library.rs | `update_track_tags` | 核心已映射 |
| lyrics.rs | `get_lyrics` | 核心已映射 |
| lyrics.rs | `search_local_lyric_candidates` | 核心已映射 |
| lyrics.rs | `apply_local_lyric_candidate` | 核心已映射 |
| lyrics.rs | `clear_local_lyric_match` | 核心已映射 |
| lyrics.rs | `export_local_lyric` | 核心已映射 |
| mod.rs | `resolve_play` | 核心已映射 |
| mod.rs | `blocking` | 核心已映射 |
| navidrome.rs | `navidrome_save` | UI 已接入 |
| navidrome.rs | `navidrome_connect` | UI 已接入 |
| navidrome.rs | `navidrome_forget` | 核心已映射 |
| navidrome.rs | `navidrome_search` | UI 已接入 |
| navidrome.rs | `navidrome_albums` | 核心已映射 |
| navidrome.rs | `navidrome_album_songs` | 核心已映射 |
| navidrome.rs | `navidrome_all_songs` | 核心已映射 |
| navidrome.rs | `navidrome_play` | UI 已接入 |
| navidrome.rs | `navidrome_lyric` | UI 已接入 |
| netease.rs | `netease_search` | UI 已接入 |
| netease.rs | `netease_search_suggest` | 核心已映射 |
| netease.rs | `netease_search_typed` | 核心已映射 |
| netease.rs | `netease_artist_tracks` | 核心已映射 |
| netease.rs | `netease_album_tracks` | 核心已映射 |
| netease.rs | `netease_playlist_tracks` | 核心已映射 |
| netease.rs | `netease_play` | UI 已接入 |
| netease.rs | `netease_status` | 核心已映射 |
| netease.rs | `netease_qr_create` | UI 已接入 |
| netease.rs | `netease_qr_check` | UI 已接入 |
| netease.rs | `netease_like_list` | 核心已映射 |
| netease.rs | `netease_like` | UI 已接入 |
| netease.rs | `netease_lyric` | UI 已接入 |
| netease.rs | `netease_logout` | 核心已映射 |
| netease.rs | `netease_toplists` | UI 已接入 |
| netease.rs | `netease_toplist_tracks` | UI 已接入 |
| netease.rs | `netease_random_playlist` | 核心已映射 |
| netease.rs | `netease_daily_recommend` | UI 已接入 |
| netease.rs | `netease_personal_fm` | 核心已映射 |
| netease.rs | `netease_user_playlists` | 核心已映射 |
| netease.rs | `netease_import_playlist` | 核心已映射 |
| playback.rs | `list_output_devices` | 核心已映射 |
| playback.rs | `set_output_device` | 核心已映射 |
| playback.rs | `engine_preload_next` | 核心已映射 |
| playback.rs | `play_track` | 核心已映射 |
| playback.rs | `set_wasapi_exclusive` | UI 已接入 |
| playback.rs | `play_pause` | 核心已映射 |
| playback.rs | `get_play_state` | 核心已映射 |
| playback.rs | `pause` | 核心已映射 |
| playback.rs | `resume` | 核心已映射 |
| playback.rs | `stop` | 核心已映射 |
| playback.rs | `seek` | 核心已映射 |
| playback.rs | `set_volume_live` | 核心已映射 |
| playback.rs | `set_volume` | 核心已映射 |
| playback.rs | `set_speed` | 核心已映射 |
| playback.rs | `set_eq` | 核心已映射 |
| playback.rs | `set_audio_dsp` | 核心已映射 |
| playback.rs | `fx_set_enabled` | 核心已映射 |
| playback.rs | `sleep_timer_set` | 核心已映射 |
| playlists.rs | `list_playlists` | 核心已映射 |
| playlists.rs | `get_playlist_entries` | 核心已映射 |
| playlists.rs | `create_playlist` | 核心已映射 |
| playlists.rs | `delete_playlist` | 核心已映射 |
| playlists.rs | `delete_playlists` | 核心已映射 |
| playlists.rs | `rename_playlist` | 核心已映射 |
| playlists.rs | `reorder_playlists` | 核心已映射 |
| playlists.rs | `add_to_playlist` | 核心已映射 |
| playlists.rs | `add_tracks_to_playlist` | 核心已映射 |
| playlists.rs | `export_playlist_m3u` | 核心已映射 |
| playlists.rs | `import_playlist_m3u` | 核心已映射 |
| playlists.rs | `remove_from_playlist` | 核心已映射 |
| playlists.rs | `add_online_to_playlist` | 核心已映射 |
| playlists.rs | `save_queue_playlist` | 核心已映射 |
| playlists.rs | `add_online_tracks_to_playlist` | 核心已映射 |
| playlists.rs | `remove_playlist_entry` | 核心已映射 |
| playlists.rs | `remove_playlist_entries` | 核心已映射 |
| playlists.rs | `save_manual_order` | 核心已映射 |
| playlists.rs | `get_manual_order` | 核心已映射 |
| playlists.rs | `reorder_playlist` | 核心已映射 |
| qq.rs | `qq_search` | UI 已接入 |
| qq.rs | `qq_search_suggest` | 核心已映射 |
| qq.rs | `qq_play` | UI 已接入 |
| qq.rs | `qq_lyric` | UI 已接入 |
| qq.rs | `qq_qr_create` | 核心已映射 |
| qq.rs | `qq_qr_check` | 核心已映射 |
| qq.rs | `qq_wx_qr_create` | 核心已映射 |
| qq.rs | `qq_wx_qr_check` | 核心已映射 |
| qq.rs | `qq_status` | 核心已映射 |
| qq.rs | `qq_logout` | 核心已映射 |
| qq.rs | `qq_toplists` | UI 已接入 |
| qq.rs | `qq_toplist_tracks` | UI 已接入 |
| qq.rs | `qq_random_playlist` | 核心已映射 |
| qq.rs | `qq_user_playlists` | 核心已映射 |
| qq.rs | `qq_import_playlist` | 核心已映射 |
| qq.rs | `qq_search_typed` | 核心已映射 |
| qq.rs | `qq_singer_tracks` | 核心已映射 |
| qq.rs | `qq_album_tracks` | 核心已映射 |
| qq.rs | `qq_playlist_tracks` | 核心已映射 |
| recognize.rs | `recognize_stop` | UI 已接入 |
| recognize.rs | `recognize_start` | UI 已接入 |
| settings.rs | `set_play_quality` | UI 已接入 |
| settings.rs | `set_close_action` | UI 已接入 |
| settings.rs | `get_settings` | UI 已接入 |
| settings.rs | `set_language` | 核心已映射 |
| settings.rs | `sync_system_lang` | 核心已映射 |
| settings.rs | `set_auto_update` | UI 已接入 |
| settings.rs | `get_cache_dir` | 核心已映射 |
| settings.rs | `set_cache_dir` | 核心已映射 |
| settings.rs | `clear_cache` | UI 已接入 |
| settings.rs | `cache_stats` | UI 已接入 |
| settings.rs | `set_cache_limit` | UI 已接入 |
| settings.rs | `global_hotkeys_get` | UI 已接入 |
| settings.rs | `global_hotkeys_set` | UI 已接入 |
| skin.rs | `asset_scope_allow` | UI 已接入 |
| skin.rs | `prepare_skin_image` | 核心已映射 |
| skin.rs | `remove_skin_image` | 核心已映射 |
| sources.rs | `list_sources` | 核心已映射 |
| sources.rs | `add_source` | 核心已映射 |
| sources.rs | `delete_source` | 核心已映射 |
| sources.rs | `play_source` | 核心已映射 |
| updater.rs | `check_update` | UI 已接入 |
| updater.rs | `auto_check_update` | 核心已映射 |
| updater.rs | `download_update` | 核心已映射 |
| updater.rs | `cancel_update_download` | 核心已映射 |
| updater.rs | `install_update` | 核心已映射 |
| window.rs | `enter_mini_mode` | 核心已映射 |
| window.rs | `exit_mini_mode` | 核心已映射 |
| window.rs | `set_fullscreen` | 核心已映射 |
| window.rs | `trim_memory` | 核心已映射 |
| window.rs | `main_paint_ready` | 核心已映射 |
| window.rs | `drain_wake_events` | 核心已映射 |
| window.rs | `get_app_info` | 核心已映射 |
| window.rs | `open_url` | 核心已映射 |
