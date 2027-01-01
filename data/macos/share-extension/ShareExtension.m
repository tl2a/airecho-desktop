// "AirEcho" in the macOS Share menu (Finder → right-click → Share…).
//
// A Share Extension has to be its own sandboxed bundle inside the app
// (AirEcho.app/Contents/PlugIns/ShareExtension.appex). This one shows no window: it opens
// the shared files with the AirEcho.app it is part of, exactly like Finder's
// "Open With → AirEcho", so they arrive in `app.connect_open` (src/main.rs).
//
// Built by scripts/macos-share-extension.sh.

#import <Cocoa/Cocoa.h>

static NSString *const kFileURLType = @"public.file-url";

@interface AirEchoShareViewController : NSViewController
@end

@implementation AirEchoShareViewController

- (void)loadView {
    self.view = [[NSView alloc] initWithFrame:NSZeroRect]; // nothing to show; no nib
}

- (void)beginRequestWithExtensionContext:(NSExtensionContext *)context {
    [super beginRequestWithExtensionContext:context];

    NSMutableArray<NSItemProvider *> *providers = [NSMutableArray array];
    for (NSExtensionItem *item in context.inputItems) {
        for (NSItemProvider *provider in item.attachments) {
            if ([provider hasItemConformingToTypeIdentifier:kFileURLType]) {
                [providers addObject:provider];
            }
        }
    }

    // Loads finish in any order on any thread: collect on the main queue, keep the order
    NSMutableDictionary<NSNumber *, NSURL *> *loaded = [NSMutableDictionary dictionary];
    dispatch_group_t group = dispatch_group_create();
    [providers enumerateObjectsUsingBlock:^(NSItemProvider *provider, NSUInteger index, BOOL *stop) {
        dispatch_group_enter(group);
        (void)[provider loadObjectOfClass:NSURL.class
                        completionHandler:^(NSURL *url, NSError *error) {
            dispatch_async(dispatch_get_main_queue(), ^{
                if (url.isFileURL) {
                    loaded[@(index)] = url;
                } else {
                    NSLog(@"AirEcho: could not read a shared item: %@", error);
                }
                dispatch_group_leave(group);
            });
        }];
    }];

    dispatch_group_notify(group, dispatch_get_main_queue(), ^{
        NSMutableArray<NSURL *> *files = [NSMutableArray array];
        for (NSUInteger index = 0; index < providers.count; index++) {
            NSURL *url = loaded[@(index)];
            if (url) [files addObject:url];
        }
        // All or nothing: never silently send only a part of the selection
        if (files.count == 0 || files.count != providers.count) {
            [context cancelRequestWithError:[NSError errorWithDomain:NSCocoaErrorDomain
                                                                code:NSFileReadUnknownError
                                                            userInfo:nil]];
            return;
        }
        [self openFiles:files context:context];
    });
}

- (void)openFiles:(NSArray<NSURL *> *)files context:(NSExtensionContext *)context {
    // AirEcho.app/Contents/PlugIns/ShareExtension.appex → AirEcho.app
    NSURL *app = NSBundle.mainBundle.bundleURL.URLByDeletingLastPathComponent
                     .URLByDeletingLastPathComponent.URLByDeletingLastPathComponent;
    NSWorkspaceOpenConfiguration *configuration = [NSWorkspaceOpenConfiguration configuration];
    configuration.activates = NO; // stay in Finder; AirEcho reports through notifications
    [NSWorkspace.sharedWorkspace openURLs:files
                     withApplicationAtURL:app
                            configuration:configuration
                        completionHandler:^(NSRunningApplication *running, NSError *error) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (error) {
                NSLog(@"AirEcho: could not open the app: %@", error);
                [context cancelRequestWithError:error];
            } else {
                [context completeRequestReturningItems:@[] completionHandler:nil];
            }
        });
    }];
}

@end
