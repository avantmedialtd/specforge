export default function ErrorPage() {
    return (
        <section className="site-shell page-shell not-found">
            <p className="step-label">404</p>
            <h1 className="page-title">Page not found</h1>
            <p className="page-intro">
                That page does not exist. The documentation index lists everything on this site.
            </p>
            <a href="/docs" className="btn-primary">
                Read the docs
            </a>
        </section>
    );
}
