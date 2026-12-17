import RevenueCat
import WebKit

@MainActor
final class StoreBridge: NSObject, WKScriptMessageHandler {
    private weak var host: GameController?
    private var busy = false
    private static let productIDs = ["sow_gems_500", "sow_gems_1200", "sow_gems_2600"]

    static func install(in configuration: WKWebViewConfiguration, host: GameController) {
        let bridge = StoreBridge()
        bridge.host = host
        let content = configuration.userContentController
        // The remote page cannot send arbitrary products, account IDs or purchase actions.
        content.add(bridge, contentWorld: .defaultClient, name: "openGemStore")
        let script = """
        if (location.origin === 'https://shadowsofwar.io' && /^\\/play\\/?$/.test(location.pathname)) {
            document.addEventListener('click', event => {
                if (!event.isTrusted || !event.target.closest?.('button.sow-menu__gems')) return;
                event.preventDefault();
                event.stopImmediatePropagation();
                window.webkit.messageHandlers.openGemStore.postMessage(null);
            }, true);
        }
        """
        content.addUserScript(WKUserScript(source: script, injectionTime: .atDocumentStart,
                                           forMainFrameOnly: true, in: .defaultClient))
    }

    private struct Menu: Decodable {
        let account: String
        let gems: String
        let restore: String
        let bundles: [BundleInfo]

        struct BundleInfo: Decodable {
            let product_id: String
            let gems: Int
        }
    }

    func userContentController(_ userContentController: WKUserContentController,
                               didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let browser = message.webView,
              browser === host?.viewIfLoaded, GameController.isGame(message.frameInfo.request.url),
              GameController.isGame(browser.url), !busy, host?.presentedViewController == nil else { return }
        Task { await openStore(browser) }
    }

    private func openStore(_ browser: WKWebView) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        do {
            let script = """
            const state = JSON.parse(window.SOW_MENU_STATE);
            return JSON.stringify({account: state.account_id, bundles: state.store.gem_bundles,
                                   gems: SOW_t('store.gems'), restore: SOW_t('store.restore_purchases')});
            """
            let raw = try await browser.callAsyncJavaScript(script, contentWorld: .page)
            guard let json = raw as? String,
                  let menu = try? JSONDecoder().decode(Menu.self, from: Data(json.utf8)),
                  menu.account.range(of: "^(?:[0-9a-fA-F]{32}|[0-9a-fA-F]{8}(-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12})$",
                                     options: .regularExpression) != nil,
                  let key = Bundle.main.object(forInfoDictionaryKey: "SOWRevenueCatIOSPublicKey") as? String,
                  key.hasPrefix("appl_") else {
                return showError("Store account unavailable.")
            }
            if !Purchases.isConfigured {
                Purchases.configure(withAPIKey: key, appUserID: menu.account)
            } else if Purchases.shared.appUserID != menu.account {
                _ = try await Purchases.shared.logIn(menu.account)
            }
            let offerings = try? await Purchases.shared.offerings()
            let packages = offerings?.current?.availablePackages ?? []
            guard let host, host.presentedViewController == nil, GameController.isGame(browser.url) else { return }
            let sheet = UIAlertController(title: menu.gems, message: nil, preferredStyle: .actionSheet)
            for id in Self.productIDs {
                guard let package = packages.first(where: { $0.storeProduct.productIdentifier == id }),
                      let bundle = menu.bundles.first(where: { $0.product_id == id }) else { continue }
                let title = "\(bundle.gems) \(menu.gems) · \(package.localizedPriceString)"
                sheet.addAction(UIAlertAction(title: title, style: .default) { [weak self] _ in
                    Task { await self?.checkout(package, account: menu.account, in: browser) }
                })
            }
            if sheet.actions.isEmpty { sheet.message = "No products available." }
            sheet.addAction(UIAlertAction(title: menu.restore, style: .default) { [weak self] _ in
                Task { await self?.checkout(nil, account: menu.account, in: browser) }
            })
            sheet.addAction(UIAlertAction(title: "Cancel", style: .cancel))
            sheet.popoverPresentationController?.sourceView = browser
            sheet.popoverPresentationController?.sourceRect = CGRect(x: browser.bounds.midX,
                                                                      y: browser.safeAreaInsets.top,
                                                                      width: 1, height: 1)
            host.present(sheet, animated: true)
        } catch {
            showError(error.localizedDescription)
        }
    }

    private func checkout(_ package: Package?, account: String, in browser: WKWebView) async {
        guard !busy, GameController.isGame(browser.url) else { return }
        busy = true
        defer { busy = false }
        do {
            let active = try await browser.evaluateJavaScript(
                "JSON.parse(window.SOW_MENU_STATE).account_id", contentWorld: .page)
            guard active as? String == account, Purchases.shared.appUserID == account else {
                return showError("Account changed. Open the store again.")
            }
            if let package {
                let result = try await Purchases.shared.purchase(package: package)
                guard !result.userCancelled else { return }
            } else {
                _ = try await Purchases.shared.restorePurchases()
            }
            // The server credits gems asynchronously. Only request fresh state, never add a local balance.
            guard GameController.isGame(browser.url) else { return }
            let refresh = """
            const state = () => JSON.parse(window.SOW_MENU_STATE);
            const before = state().gems;
            const delays = purchased ? [1000, 2500, 5000, 10000] : [];
            function update() {
                const current = state();
                if (current.account_id !== account || current.gems !== before) return;
                window.SOW_menu_command(JSON.stringify({type:'refresh_profile'}));
                if (delays.length) setTimeout(update, delays.shift());
            }
            update();
            """
            _ = try await browser.callAsyncJavaScript(refresh, arguments: [
                "account": account, "purchased": package != nil
            ], contentWorld: .page)
        } catch {
            showError(error.localizedDescription)
        }
    }

    private func showError(_ message: String) {
        let alert = UIAlertController(title: "Shadows of War", message: message, preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: "OK", style: .default))
        host?.present(alert, animated: true)
    }
}
