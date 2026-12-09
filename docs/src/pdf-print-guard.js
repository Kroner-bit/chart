// mdbook-pdf workaround (HollowMan6/mdbook-pdf#78): newer Chrome versions
// call window.print() on the print.html page themselves, which makes
// mdbook-pdf's own Page.printToPDF fail with -32000 ("Page is already
// being printed"). Neutralize the in-page print call so the renderer's
// CDP print succeeds.
if (window.location.pathname.endsWith("/print.html")) {
    window.print = () => {};
}
