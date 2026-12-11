use core::fmt;
use std::future::{ready, Ready};

use super::dto::TokenClaims;
use crate::common::AppState;
use actix_web::error::ErrorUnauthorized;
use actix_web::{dev::Payload, Error as ActixWebError};
use actix_web::{http, web, FromRequest, HttpMessage, HttpRequest};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct ErrorResponse {
    status: String,
    message: String,
}

impl fmt::Display for ErrorResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", serde_json::to_string(&self).unwrap())
    }
}

pub struct AuthenticatedUser {
    pub user_id: i64,
    pub role: String,
}

impl FromRequest for AuthenticatedUser {
    type Error = ActixWebError;
    type Future = Ready<Result<Self, Self::Error>>;
    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let data = req.app_data::<web::Data<AppState>>().unwrap();

        let token = req
            .cookie("token")
            .map(|c| c.value().to_string())
            .or_else(|| {
                req.headers()
                    .get(http::header::AUTHORIZATION)
                    .map(|h| h.to_str().unwrap().split_at(7).1.to_string())
            });

        if token.is_none() {
            // if req.method() == http::Method::OPTIONS || req.method() == http::Method::GET {
            //     return ready(Ok(AuthenticatedUser {
            //         user_id: GUEST_USER_ID,
            //         is_guest: true,
            //     }));
            // }
            let json_error = ErrorResponse {
                status: "fail".to_string(),
                message: "You are not logged in, please provide token".to_string(),
            };
            return ready(Err(ErrorUnauthorized(json_error)));
        }

        let claims = match decode::<TokenClaims>(
            &token.unwrap(),
            &DecodingKey::from_secret(data.config.jwt_secret.as_ref()).expect("invalid JWT secret"),
            &Validation::default(),
        ) {
            Ok(c) => c.claims,
            Err(_) => {
                let json_error = ErrorResponse {
                    status: "fail".to_string(),
                    message: "Invalid token".to_string(),
                };
                return ready(Err(ErrorUnauthorized(json_error)));
            }
        };

        let user_id = claims.sub;
        let user_id = user_id.parse::<i64>().unwrap();
        // let method = req.method();
        // if (method == "PUT" || 
        //         method == "POST" || 
        //         method == "DELETE" ||
        //         method == "PATCH") && claims.role != "admin" {
        //             return ready(Err(ErrorUnauthorized("{\"msg\": \"Invalid role\"}".to_string())));
        // }

        req.extensions_mut().insert::<i64>(user_id);

        ready(Ok(AuthenticatedUser {
            user_id,
            role: claims.role,
        }))
    }
}
