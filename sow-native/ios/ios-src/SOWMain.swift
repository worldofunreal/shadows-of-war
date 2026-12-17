import UIKit
import WebKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication,
                     configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }
}

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession,
               options connectionOptions: UIScene.ConnectionOptions) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = UIWindow(windowScene: scene)
        window.rootViewController = GameController()
        self.window = window
        window.makeKeyAndVisible()
    }
}

final class GameController: UIViewController, WKNavigationDelegate, WKUIDelegate {
    static let game = URL(string: "https://shadowsofwar.io/play/?sow_platform=ios")!
    private weak var login: WKWebView?
    private let spinner = UIActivityIndicatorView(style: .large)

    static func isGame(_ url: URL?) -> Bool {
        guard let url else { return false }
        return isProduction(url) && url.path == game.path
    }

    private static func isProduction(_ url: URL) -> Bool {
        url.scheme == "https" && url.host == game.host && (url.port ?? 443) == 443
    }

    override var prefersStatusBarHidden: Bool { true }

    override func loadView() {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .default()
        configuration.allowsInlineMediaPlayback = true
        // Sign-in opens its popup after awaiting the OAuth configuration.
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = true
        StoreBridge.install(in: configuration, host: self)
        let browser = WKWebView(frame: .zero, configuration: configuration)
        browser.navigationDelegate = self
        browser.uiDelegate = self
        browser.isOpaque = false
        browser.backgroundColor = .black
        // The production shell applies env(safe-area-inset-*) to its own controls.
        browser.scrollView.contentInsetAdjustmentBehavior = .never
        browser.scrollView.bounces = false
        #if DEBUG
        if #available(iOS 16.4, *) { browser.isInspectable = true }
        #endif
        view = browser
        spinner.color = .white
        spinner.translatesAutoresizingMaskIntoConstraints = false
        browser.addSubview(spinner)
        NSLayoutConstraint.activate([
            spinner.centerXAnchor.constraint(equalTo: browser.centerXAnchor),
            spinner.centerYAnchor.constraint(equalTo: browser.centerYAnchor)
        ])
        loadGame(browser)
    }

    private func loadGame(_ browser: WKWebView) {
        spinner.startAnimating()
        browser.load(URLRequest(url: Self.game))
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        guard action.targetFrame?.isMainFrame != false else { return decisionHandler(.allow) }
        guard let url = action.request.url, url.scheme == "https" else {
            return decisionHandler(.cancel)
        }
        if Self.isGame(url) {
            if action.targetFrame == nil {
                webView.load(action.request)
                return decisionHandler(.cancel)
            }
            return decisionHandler(.allow)
        }
        if Self.isProduction(url), url.path.hasPrefix("/api/auth/oauth/login/"),
           action.targetFrame == nil, Self.isGame(webView.url) {
            return decisionHandler(.allow)
        }
        decisionHandler(.cancel)
        if action.navigationType == .linkActivated ||
            (action.targetFrame == nil && Self.isProduction(url)) {
            UIApplication.shared.open(url)
        }
    }

    // Use the supplied configuration so the callback retains the opener and PKCE transaction.
    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        guard action.sourceFrame.isMainFrame, Self.isGame(webView.url),
              let url = action.request.url, Self.isProduction(url),
              url.path.hasPrefix("/api/auth/oauth/login/"), presentedViewController == nil else {
            return nil
        }
        let popup = WKWebView(frame: .zero, configuration: configuration)
        popup.uiDelegate = self
        login = popup
        let screen = UIViewController()
        screen.view = popup
        screen.navigationItem.leftBarButtonItem = UIBarButtonItem(
            barButtonSystemItem: .cancel, target: self, action: #selector(closeLogin))
        present(UINavigationController(rootViewController: screen), animated: true)
        return popup
    }

    @objc private func closeLogin() {
        guard login != nil else { return }
        dismiss(animated: true)
    }

    func webViewDidClose(_ webView: WKWebView) {
        if webView === login { closeLogin() }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        loadGame(webView)
    }

    // The web loader takes over before the last images finish downloading.
    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        spinner.stopAnimating()
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!,
                 withError error: Error) {
        showRetry(webView, error)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        showRetry(webView, error)
    }

    private func showRetry(_ browser: WKWebView, _ error: Error) {
        guard (error as NSError).code != NSURLErrorCancelled else { return }
        spinner.stopAnimating()
        guard presentedViewController == nil else { return }
        let alert = UIAlertController(title: "Shadows of War", message: error.localizedDescription,
                                      preferredStyle: .alert)
        alert.addAction(UIAlertAction(title: "Retry", style: .default) { [weak self] _ in
            self?.loadGame(browser)
        })
        present(alert, animated: true)
    }
}
