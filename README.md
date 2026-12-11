# Open-WMS

## Installation

Requires Rust edition 2021 or later


### Build

1. Clone the project locally
2. Build the backend: run `cargo build --release`
3. Build the frontend: run `cd ./client/frontend` and then `yarn build`

### Docker

Build with `docker build -t open-wms .`. The image compiles in sqlx offline mode using the
query data checked into `.sqlx/`. After adding or changing a `query!`/`query_as!` macro, regenerate
it against a local database with `cargo sqlx prepare` (sqlx-cli 0.9) and commit the result.

The image contains the backend binary and the built web frontend, served together on port 8080.
At runtime pass `DATABASE_URL`, `JWT_SECRET`,
`JWT_EXPIRED_IN` and `JWT_MAXAGE`, and mount the database, e.g.
`docker run -p 8080:8080 -v $PWD/temp.db:/app/data.db -e DATABASE_URL=sqlite:///app/data.db ... open-wms`.

### Run

1. Use the scripts in the sql directory to migrate and bootstrap the database
2. Create a .env file from the .env.example file replacing
3. DATABASE_URL with the database username, password, hostname and port, and schema
4. Run `cargo run` to build and run locally -or-
5. Run `target/permission` to run the production deployable

### Development

Run `cargo run` to run the backend -or-
Use the docker-compose.yaml file to run the application and all of it dependencies

#### Modifying and Contributing Code

The backend is located in the src directory, it is written in Rust and currently uses the Actix web framework, the Diesel ORM framework, and Serde for JSON parsing.
The backend currently only works with a MySQL/MariaDB database.

The frontend code is meant as an example of how to access the backend and has two parts.

1. client/frontend is written in React/Typescript and is used to create users, roles, and permissions.
2. client/usages is a collection of frontend and backend examples of usages <TBD>

# Modules
* mod - contains all of the API endpoints
  * GET: get_xxx() or get_all_xxx()
  * PUT: put_xxx()
  * POST: post_xxx()
* service - all service methods
  * find_xxx() -> -> Result<u64, DbError>- find a single record
  * find_all_xxx() - finds a collection of records
  * save_xxx(r: xxxDto) -> Result<u64, DbError> saves a record returning its id
  * update_xxx(id: i64, d: xxxDto) -> Result<u64, DbError> updates a record returning number of records update


# HTTP Handler param order

1. Path variables: `path: web::Path<(u64,u64)>,`
2. Query variables: `web::Query(query): web::Query<HashMap<String, String>>,`
3. Request body: `web::Json(body): web::Json<Storage>,`
4. Req Headers: `date: web::Header<header::Date>,`
5. Auth User: `auth: jwt_auth::AuthenticatedUser,`
6. Data(AppState) `app_state: web::Data<AppState>,`

