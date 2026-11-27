#ifndef BLOCK98_FFI_H
#define BLOCK98_FFI_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct Block98Handle Block98Handle;

char *block98_list_devices_json(void);
char *block98_layout_json(void);
char *block98_standard_catalog_json(void);
char *block98_fn_guide_json(void);
char *block98_permissions_json(void);
bool block98_request_input_monitoring(void);
bool block98_request_accessibility(void);

Block98Handle *block98_open_device(const char *device_id, char **out_err);
Block98Handle *block98_open_device_with_mode(const char *device_id, bool manage_driver, char **out_err);
void block98_set_session_manages_driver(Block98Handle *handle, bool manage);
bool block98_is_background_driver_running(void);
int32_t block98_background_driver_pid(void);
bool block98_notify_driver_reload(void);
bool block98_notify_driver_quit(void);
void block98_close_device(Block98Handle *handle);

char *block98_load_config_json(Block98Handle *handle, char **out_err);
char *block98_apply_config_json(Block98Handle *handle, const char *config_json, char **out_err);
char *block98_poll_telemetry_json(Block98Handle *handle, char **out_err);
char *block98_drain_key_events_json(Block98Handle *handle, uint64_t after_seq, char **out_err);
char *block98_switch_profile_json(Block98Handle *handle, const char *profile_id, char **out_err);
char *block98_notify_frontmost_bundle(Block98Handle *handle, const char *bundle_id, char **out_err);
char *block98_set_fkey_mode_json(Block98Handle *handle, uint8_t mode, char **out_err);
char *block98_probe_hardware_json(Block98Handle *handle, char **out_err);
bool block98_set_leds(Block98Handle *handle, uint8_t bitmask, char **out_err);
void block98_restart_hid_monitor(Block98Handle *handle);
bool block98_sync_health(Block98Handle *handle, bool force_reapply);
bool block98_trigger_action_json(Block98Handle *handle, const char *action_json, char **out_err);

void block98_free_string(char *ptr);

#ifdef __cplusplus
}
#endif

#endif
