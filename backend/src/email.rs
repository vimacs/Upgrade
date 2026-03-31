use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::Config;

pub struct EmailClient {
    mailer: Option<AsyncSmtpTransport<Tokio1Executor>>,
    from: String,
    base_url: String,
}

impl EmailClient {
    pub fn new(config: &Config) -> Self {
        let mailer = if let (Some(host), Some(user), Some(pass)) =
            (&config.smtp_host, &config.smtp_user, &config.smtp_pass)
        {
            let creds = Credentials::new(user.clone(), pass.clone());
            let transport = AsyncSmtpTransport::<Tokio1Executor>::relay(host)
                .expect("Invalid SMTP host")
                .credentials(creds)
                .build();
            Some(transport)
        } else {
            tracing::warn!("SMTP not configured - emails will be logged only");
            None
        };

        Self {
            mailer,
            from: config
                .smtp_from
                .clone()
                .unwrap_or_else(|| "noreply@upgrade.local".into()),
            base_url: config.base_url.clone(),
        }
    }

    pub async fn send_verification_email(
        &self,
        to: &str,
        token: &str,
    ) -> Result<(), anyhow::Error> {
        let verify_url = format!("{}/api/auth/verify?token={}", self.base_url, token);

        let body = format!(
            "Welcome to Upgrade!\n\n\
             Please verify your email by clicking the link below:\n\n\
             {verify_url}\n\n\
             This link expires in 24 hours.\n\n\
             If you did not create an account, ignore this email."
        );

        if let Some(mailer) = &self.mailer {
            let email = Message::builder()
                .from(self.from.parse()?)
                .to(to.parse()?)
                .subject("Verify your email - Upgrade")
                .header(ContentType::TEXT_PLAIN)
                .body(body.clone())?;

            mailer.send(email).await?;
            tracing::info!(to, "Verification email sent");
        } else {
            // Dev mode: log the link.
            tracing::info!(
                to,
                verify_url,
                "DEV - verification link (no SMTP configured)"
            );
        }

        Ok(())
    }
}
