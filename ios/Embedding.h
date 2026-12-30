#import <UIKit/UIKit.h>
#include <stdbool.h>

void skyshield_game_ios_register_app(void);
void skyshield_game_ios_set_haptic(void (*callback)(int));
void skyshield_game_ios_set_orientation_callbacks(bool (*is_tablet)(void),
                                                  void (*apply)(int));
void skyshield_game_ios_set_notification_callback(
    void (*callback)(bool enabled, int hour, int minute, const char *title,
                     const char *body));
void skyshield_game_ios_set_share_callback(void (*callback)(const char *path,
                                                            const char *text));
void skyshield_game_ios_set_preferences(bool dark, bool reduce_motion);
void gpui_ios_set_embedded(void);
void gpui_ios_run_demo(void);
void *gpui_ios_get_window(void);
void *gpui_ios_view_controller(void *window);
void gpui_ios_layout_view(void *window);
bool gpui_ios_request_frame(void *window);
void gpui_ios_set_frame_waker(void *window, void (*waker)(void *),
                              void *context);
void gpui_ios_did_become_active(void *app);
void gpui_ios_will_resign_active(void *app);
