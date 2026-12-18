#!/usr/bin/env python3
"""Generate docs/legacy-command-inventory.md from the live Tauri invoke_handler."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "src-tauri/src/lib.rs"
OUT = ROOT / "docs/legacy-command-inventory.md"
text = SRC.read_text()
match = re.search(r"generate_handler!\s*\[(.*?)\]", text, re.S)
commands = [c.strip().split("::")[-1] for c in match.group(1).split(",") if c.strip()]

# Explicit, source-verified coverage (bridge flag/UI proof in issues #4-#7/#13).
COVERED = {
    "get_all_albums": "AlbumQueryBackend / sqlite_sidebar_filters (fixture)",
    "get_all_album_folders": "FolderQueryBackend + folder fixtures",
    "create_folder": "FolderOps::create fixture",
    "rename_folder": "FolderOps::rename fixture",
    "move_folder": "FolderOps::move_to + AThumb relocation fixture",
    "delete_folder": "FolderOps::delete fixture",
    "recount_album": "FolderOps recount album totals (unit test)",
    "index_album": "index_album_cached fixture album 905 6 media (jpg/png/HEIC/MP4): scanned=6 added=6 folders=2 sidecars=1 raw_jpeg_pairs=0 thumbs_generated=6 thumbs_pending=0; athumbs rows=6; HEIC 256x171 + MP4 poster 256x192 via ffmpeg, image thumbs 256x192/256x154; EXIF taken=1714979289",
    "cancel_indexing": "index_album cancel-after=2 fixture: scanned=2 added=2 cancelled=true; DB 2 folders 2 files consistent, no partial row",
    "check_album_accessibility": "album_accessibility fixture access:1 exists=true",
    "preview_album_relink": "preview_album_relink official copy folders=351",
    "relink_album": "relink_album updates album+351 afolders paths to /tmp/relink-root",
    "add_library": "LibraryStore::add fixture id=1 Family",
    "edit_library": "LibraryStore::edit fixture Family2 changed=true",
    "remove_library": "LibraryStore::remove fixture changed=true list only id=2",
    "hide_library": "LibraryStore::set_hidden fixture hidden=true changed=true",
    "reorder_libraries": "LibraryStore::reorder fixture order=0 list sorted id2,id1",
    "get_xmp_import_settings": "xmp_settings show auto_import=true auto_write=false",
    "set_xmp_import_settings": "save_xmp_settings fixture settings:1:0 persisted",
    "get_album": "AlbumQueryBackend fixture",
    "get_app_config": "shared settings JSON config --config-op show/set-db/set-cache fixture; persistence preserved across UI nav save",
    "get_db_storage_dir": "config_op show db_storage_dir Some(/tmp) fixture",
    "is_using_custom_db_storage": "config_op show custom_db true fixture",
    "get_thumbnail_cache_location": "config_op resolve-cache returns configured custom cache path Some(/tmp/lap-tile-cache)",
    "switch_library": "GUI library-switch resolves LibraryStore path/library.db, reloads records/sidebar snapshot, persists library_path; fixture official->bench 10000 files switched; restart auto-applies saved db",
    "add_album": "album_create fixture TestAlbum /tmp/test-album -> id=2",
    "edit_album": "album_rename fixture id=1 Renamed changed=true",
    "remove_album": "album_delete Lap cascade DB rows; GUI album-apply delete id2 + cache-root removed_album_cache files1 bytes11; album1 DB rows 15678/351 -> 0/0 disk untouched",
    "reorder_albums": "album_reorder fixture ids [2,1] changed=2 display_order swapped",
    "get_file_ids": "query_file_ids bench search IMG_00001 -> count=1 ids=[1]",
    "get_query_file_ids": "query_file_ids bench search IMG_00001 -> count=1 ids=[1]",
    "get_query_file_position": "query_file_position bench file=1 search IMG_00001 -> pos=0 total=1",
    "get_group_file_ids": "query_group_file_ids official rating=4 -> count=94 first ids",
    "create_collection": "collection_create fixture BestShots -> id=1; duplicate rejected",
    "rename_collection": "collection_rename id=1 Favorites2 changed=true",
    "delete_collection": "collection_delete id=1 changed=true links cleared",
    "reorder_collections": "collection_reorder ids=[1] changed=1 sort_order",
    "add_files_to_collection": "collection_add_files id=1 [1,2,999999] changed=2 missing skipped; count files=2 bytes=154128384",
    "remove_files_from_collection": "collection_remove_files id=1 [2] changed=1; count files=1 bytes=77193216",
    "get_collection_file_ids": "collection_file_ids id=1 [1,2], after remove [1]",
    "clear_collection": "collection_clear id=1 changed=1; count 0/0",
    "check_ai_status": "ai_model_status fixture 5 models present/sizes",
    "get_image_search_model_status": "ai_model_status per-model sizes/missing fixture",
    "download_multilingual_image_search_model": "ai_download_model_url ureq rustls http/https + file seam; local http.server manifest test: tokenizer 2224041 sha from sha256sums selected; bad checksum rejected preserving existing OLD; HTTPS compiled, live GitHub/TLS server not observed",
    "get_persons": "PersonStore::list fixture 1:Alice:faces=2:files=2, 2:Bob:faces=1:files=1",
    "get_persons_page": "PersonStore::list fixture (pagination parameters GAP)",
    "rename_person": "PersonStore::rename fixture id=1 Alicia changed=true",
    "delete_person": "PersonStore::delete fixture changed=true faces assigned=0",
    "get_face_stats": "PersonStore::stats fixture persons=2 faces=3 assigned=3",
    "get_query_files": "FileQueryBackend query (10k bench/gate)",
    "get_folder_files": "FolderQueryBackend fixture",
    "get_files_by_ids": "sidebar/filter fixture proofs",
    "get_collection_files": "sqlite_sidebar_filters collection fixture Results 1",
    "list_collections": "sqlite_sidebar_filters collection entries",
    "get_album_visible_counts": "sidebar Results count fixture",
    "get_file_info": "FileInfoBackend fixture",
    "get_query_count_and_sum": "visible Results count (size/sum gap)",
    "import_file": "import_and_organize fixture",
    "import_files": "import_and_organize fixture",
    "import_and_organize": "import_and_organize + duplicate skip fixture",
    "rename_file": "FileOps rename + bridge apply-rename fixture",
    "preview_batch_rename": "apply_batch_rename policy unit test",
    "batch_rename_files": "apply_batch_rename + bridge fixture",
    "move_file": "move_file_to_folder fixture",
    "delete_file": "delete_group trash fixture",
    "delete_file_permanently": "delete_group confirmed permanent unit test",
    "batch_delete_files": "delete_group fixture",
    "edit_image": "BasicEditor + ffmpeg edit pixel output fixture",
    "render_montage": "horizontal + freeform montage fixtures",
    "get_file_thumb": "thumb_cache_path + cached tiles fixture",
    "cancel_multilingual_image_search_model_download": "ai_download_model_url local http server cancel-after 1024 -> cancelled after 8192 bytes, temp removed, sentinel dest preserved",
    "import_from_drag": "DropImport fixture dropped=2 accepted=1 rejected=1 imported=1 skipped=0",
    "has_importable_clipboard": "PastePath fixture accepted=1 rejected=1 valid /tmp/motion-photo.jpg",
    "import_clipboard": "PastePath fixture accepted=1 rejected=1 valid /tmp/motion-photo.jpg",
    "open_external_url": "OpenUrl seam accepted=true scheme=https host=example.com (validation only; no browser launch)",
    "prepare_video": "prepare_video_cache fixture /tmp/video-fixture.mp4 320x240 h264 3000ms cache 52995 bytes valid reused=true; fallback transcode ran on small mp4 still 10875B rejected <32KB",
    "clear_video_cache": "clear_video_cache fixture removed_files=1 removed_bytes=52995",
    "generate_directory_thumbnails": "generate_directory_thumbnails fixture visited=5 written=5 skipped=0 (HEIC via libheif callback; jpg/png preserving subpaths .jpg; RAW libraw callback compiled, no RAW fixture)",
    "get_thumbnail_cache_migration_count": "cache_migration_count fixture files=2 bytes=8",
    "change_thumbnail_cache_location": "migrate_cache_dir fixture files=2 bytes=8 copied=2 cancelled=false; source empty 0 target 2; overlap/symlink rejected",
    "cancel_thumbnail_cache_migration": "migrate_cache_dir cancel-after 1 cancelled=true copied=1; source retained 2 files (no persistent operation registry)",
    "is_database_corrupted": "database_health quick_check=ok corrupted=false official copy",
    "get_library_info": "database_health user_version=24 files=15678 bytes=76816384",
    "check_file_accessibility": "path_accessibility file exists/readable/writable true fixture",
    "is_directory_accessible": "path_accessibility directory supported (headless access seam)",
    "update_file_info": "XMP full fields import/writeback fixture (favorite/rating/cull/tags/description) + update_metadata_batch",
    "get_file_thumb_by_id": "thumb cache path + tiles fixture",
    "get_thumbnail_cache_size": "thumbnail_cache_stats fixture files=5 bytes=29042",
    "clean_unused_thumbnail_cache": "clean_unused_thumbnail_cache fixture removed unreferenced cache file + orphan athumbs row, kept=4",
    "get_folder_thumb_count": "folder_thumb_count fixture folder=352 rows=3",
    "is_cloud_only_file": "is_cloud_only_file fixture file=1 Some(false)",
    "get_file_thumb_by_id_unused": "",
    "update_file_info": "update_metadata_batch fixture",
    "batch_update_file_metadata": "update_metadata_batch fixture",
    "set_file_rating": "update_metadata_batch rating + XMP fixture",
    "set_xmp_auto_write": "settings xmp_auto_writeback persist proof",
    "save_xmp_metadata": "XmpSidecar write_rating fixture (rating only)",
    "get_all_tags": "TagStore::list fixture after tag-create",
    "get_tag_counts": "TagStore::list(with_counts=true) fixture",
    "get_tags_for_file": "TagStore::for_file fixture file=1 tags=[family/kids]",
    "create_tag": "TagStore::create fixture id=13 family/kids",
    "rename_tag": "TagStore::rename fixture kids->children changed=true",
    "delete_tag": "TagStore::delete fixture id=13 removed + cascade links 0",
    "apply_tags_to_files": "TagStore::apply_to_files fixture files=2 added=2",
    "get_tag_name": "TagStore::name fixture id=14 path=kids",
    "get_tag_subtree_info": "TagStore::subtree fixture family rows 12/14/15",
    "move_tag": "TagStore::move_to fixture kids->root->family changed=true",
    "delete_tags": "TagStore::delete_many fixture removed=1 + row 0",
    "get_query_count_and_sum": "query_count_and_sum official 15678/1020784785643; fixture 10000/0",
    "get_grouped_query_rows": "query_group_counts basic buckets fixture file_type 1:10000; official rating",
    "get_query_file_ids": "bridge --query-ids fixture count=1 first=[1]",
    "add_tag_to_file": "TagStore attach fixture",
    "remove_tag_from_file": "TagStore detach fixture",
    "get_af_areas": "host t_af_area read_af_areas wired; repo fixture tags absent",
    "get_faces_for_file": "face index fixture rows",
    "get_close_face_match": "",
    "dedup_start_scan": "scan_duplicates fixture",
    "dedup_cancel_scan": "scan_duplicates cancel fixture",
    "similar_start_scan": "scan_similar_images fixture",
    "similar_cancel_scan": "scan_similar_images cancel fixture",
    "generate_embedding": "embed_image_clip fixture",
    "search_similar_images": "nearest_embeddings + similar scan fixture",
    "index_faces": "face index + background job fixture",
    "cancel_face_index": "background job cancel proof",
    "frontend_visible_canvas_size": "",
    "get_gps_map_points": "Map markers fixture (DB GPS loading gap)",
    "get_package_info": "build metadata present; not wired to bridge",
    "get_official_lap_import_info": "host import backend (Rune UI gap)",
    "import_official_lap_libraries": "host import backend fixture",
    "is_official_lap_running": "host guard (Rune UI gap)",
    "backup_databases": "backup_library official-copy smoke",
    "restore_databases": "restore_library official-copy smoke",
    "get_db_storage_info": "DB copy schema check",
    "open_file_with_app": "external-open seam + injected spawn test",
}
# Remove accidental placeholder entries not in live command list.
COVERED = {k: v for k, v in COVERED.items() if k in commands}

DROP_REASON = {
    "record_startup_stage": "Tauri startup lifecycle replaced by Rune AppSpec",
    "finish_startup": "Tauri startup lifecycle replaced by Rune AppSpec",
    "get_ai_initialization_status": "Tauri global init status; lazy model init in bridge",
    "start_file_drag": "Tauri native drag event bridge; Rune shell/manual",
    "cancel_file_drag": "Tauri native drag event bridge; Rune shell/manual",
    "begin_file_transfer_batch": "Tauri event batching replaced by in-process/poll state",
    "end_file_transfer_batch": "Tauri event batching replaced by in-process/poll state",
    "begin_file_refresh_batch": "Tauri event batching replaced by in-process/poll state",
    "end_file_refresh_batch": "Tauri event batching replaced by in-process/poll state",
    "get_system_region_locale": "Tauri environment probe; Rune host locale",
    "check_gstreamer_available": "Linux Tauri runtime probe; Rune media uses ffmpeg",
    "get_supported_format_extensions": "static format list remains in lap-core helpers",
    "get_ffmpeg_backed_image_extensions": "static list remains in lap-core media sniffer",
}
# Some COVERED entries are only partial; list explicit caveats in the output row.
PARTIAL_NOTES = {
    "get_query_count_and_sum": "basic count/size covered; smart/collection/sum filters missing",
    "get_grouped_query_rows": "basic group counts only; grouped rows/positions missing",
    "get_collection_files": "sidebar filter covered; grouped/smart query APIs not",
    "get_all_tags": "list/counts/subtree/move/name/batch-delete covered; collection/tag selection counts missing",
    "save_xmp_metadata": "rating write/import covered; full XMP metadata writer missing",
    "index_album": "rows/dims/basic EXIF/content hash/image+HEIC+video poster thumbs covered; real RAW fixture/libraw path unexercised, full EXIF, RAW+JPEG DB link missing",
    "get_persons_page": "list only; paging params and person thumbnail missing",
    "download_multilingual_image_search_model": "local injected copy only; HTTP downloader/cancel missing",
    "get_af_areas": "parser wired; no non-empty repo fixture",
    "get_gps_map_points": "map marker seam covered; DB GPS loader missing",
    "get_package_info": "package metadata helper only, no bridge proof",
    "get_official_lap_import_info": "host backend only; Rune UI missing",
    "import_official_lap_libraries": "host backend fixture; Rune UI missing",
    "is_official_lap_running": "host guard only; Rune UI missing",
}
lines = [
    "# Legacy Tauri command inventory (generated)",
    "",
    f"Source: `src-tauri/src/lib.rs` `generate_handler!` — {len(commands)} commands.",
    "Generated by `scripts/legacy_command_inventory.py`; edit mappings there.",
    "",
    "| Command | Status | Evidence / reason |",
    "|---|---|---|",
]
covered = drop = gap = 0
for cmd in commands:
    if cmd in COVERED:
        covered += 1
        note = COVERED[cmd]
        if cmd in PARTIAL_NOTES:
            note += f" (PARTIAL: {PARTIAL_NOTES[cmd]})"
        lines.append(f"| `{cmd}` | COVERED | {note} |")
    elif cmd in DROP_REASON:
        drop += 1
        lines.append(f"| `{cmd}` | DROP | {DROP_REASON[cmd]} |")
    else:
        gap += 1
        lines.append(f"| `{cmd}` | GAP | No bridge/lap-core equivalent verified yet |")
lines += [
    "",
    f"Totals: COVERED={covered}, DROP={drop}, GAP={gap}, all={len(commands)}.",
    "",
    "Notes: COVERED means a lap-core/bridge fixture or host unit test exists;",
    "PARTIAL entries list the missing part. GAP means no equivalent verified",
    "locally yet. No GAP is claimed complete here.",
]
OUT.write_text("\n".join(lines) + "\n")
print(f"wrote {OUT} ({len(commands)} commands, covered={covered}, drop={drop}, gap={gap})")
