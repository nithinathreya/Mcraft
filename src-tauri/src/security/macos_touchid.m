#import <Foundation/Foundation.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <dispatch/dispatch.h>
#include <string.h>

/// Returns:
///   1 = biometric authentication (Touch ID) is available & enrolled
///   2 = device owner authentication (password / Apple Watch) is available without biometrics
///   0 = unavailable
int mcraft_macos_touchid_available(void) {
    @autoreleasepool {
        LAContext *ctx = [[LAContext alloc] init];
        NSError *err = nil;
        if ([ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&err]) {
            return 1;
        }
        err = nil;
        if ([ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:&err]) {
            return 2;
        }
        return 0;
    }
}

/// Evaluates macOS Device Owner Authentication (Touch ID first, falling back to
/// Apple Watch / Mac login password).
/// Returns:
///   0 = authenticated
///   1 = cancelled by user / system / app
///   2 = unavailable (not enrolled / no passcode set)
///   3 = failed / lockout / other error (message written to err_buf)
int mcraft_macos_authenticate_device_owner(const char *reason_utf8, char *err_buf, int err_buf_len) {
    if (err_buf && err_buf_len > 0) {
        err_buf[0] = '\0';
    }
    @autoreleasepool {
        LAContext *ctx = [[LAContext alloc] init];
        NSString *reason = reason_utf8
            ? [NSString stringWithUTF8String:reason_utf8]
            : @"unlock your MCraft encrypted vault";
        if (!reason || reason.length == 0) {
            reason = @"unlock your MCraft encrypted vault";
        }

        NSError *canEvalErr = nil;
        if (![ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:&canEvalErr]) {
            if (err_buf && err_buf_len > 0 && canEvalErr) {
                const char *msg = [[canEvalErr localizedDescription] UTF8String];
                if (msg) {
                    strncpy(err_buf, msg, (size_t)(err_buf_len - 1));
                    err_buf[err_buf_len - 1] = '\0';
                }
            }
            return 2;
        }

        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block BOOL auth_ok = NO;
        __block NSInteger auth_err_code = 0;
        __block NSString *auth_err_msg = nil;

        [ctx evaluatePolicy:LAPolicyDeviceOwnerAuthentication
            localizedReason:reason
                      reply:^(BOOL success, NSError * _Nullable error) {
            auth_ok = success;
            if (error) {
                auth_err_code = error.code;
                auth_err_msg = [error localizedDescription];
            }
            dispatch_semaphore_signal(sem);
        }];

        dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);

        if (auth_ok) {
            return 0;
        }

        if (err_buf && err_buf_len > 0 && auth_err_msg) {
            const char *msg = [auth_err_msg UTF8String];
            if (msg) {
                strncpy(err_buf, msg, (size_t)(err_buf_len - 1));
                err_buf[err_buf_len - 1] = '\0';
            }
        }

        switch (auth_err_code) {
            case LAErrorUserCancel:
            case LAErrorAppCancel:
            case LAErrorSystemCancel:
                return 1;
            case LAErrorBiometryNotAvailable:
            case LAErrorBiometryNotEnrolled:
            case LAErrorPasscodeNotSet:
                return 2;
            default:
                return 3;
        }
    }
}
