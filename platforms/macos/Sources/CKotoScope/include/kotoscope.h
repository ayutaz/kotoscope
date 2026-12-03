/*
 * KotoScope engine C ABI (crates/kotoscope-ffi).
 *
 * Contract between the macOS IME (Swift) and the Rust engine. Requests and responses are
 * kotoscope-protocol messages encoded as UTF-8 JSON (see crates/kotoscope-protocol).
 * The Rust side is built as a static library (libkotoscope_ffi.a) and linked into the IME.
 */
#ifndef KOTOSCOPE_H
#define KOTOSCOPE_H

#ifdef __cplusplus
extern "C" {
#endif

typedef struct KsEngine KsEngine;

/* data_dir: KotoScope のデータディレクトリ (UTF-8)。NULL なら既定。失敗時 NULL。 */
KsEngine *ks_engine_new(const char *data_dir);

void ks_engine_free(KsEngine *engine);

/* request_json: kotoscope-protocol の Request (JSON, UTF-8)。戻り値は Response の JSON。ks_string_free で解放。 */
char *ks_engine_call(KsEngine *engine, const char *request_json);

void ks_string_free(char *s);

const char *ks_version(void); /* static string */

#ifdef __cplusplus
}
#endif

#endif /* KOTOSCOPE_H */
